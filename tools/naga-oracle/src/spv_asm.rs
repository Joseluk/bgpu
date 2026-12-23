//! A SPIR-V assembler for the `.spvasm` files of naga's tests, which naga itself hands to `spirv-as`.
//! It is driven by the grammar in `rspirv`, and numbers ids as `spirv-as` does: in order of appearance.

use rspirv::grammar::{OperandKind as Kind, OperandQuantifier as Quantifier, INSTRUCTION_TABLE};
use std::{collections::HashMap, str::FromStr};

pub fn assemble(text: &str) -> Result<Vec<u32>, String> {
    let mut a = Assembler::default();
    for (line, tokens) in lines(text)? {
        a.instruction(&tokens).map_err(|e| format!("line {line}: {e}"))?;
    }
    let mut out = vec![spirv::MAGIC_NUMBER, 0x0001_0600, 0x0007_0000, a.ids.len() as u32 + 1, 0];
    out.append(&mut a.words);
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Text(String),
    Word(String),
}

/// The tokens of each line that has any, with its number. A string may go on over several lines.
fn lines(text: &str) -> Result<Vec<(usize, Vec<Token>)>, String> {
    let mut out = Vec::new();
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => {
                if !tokens.is_empty() {
                    out.push((line, std::mem::take(&mut tokens)));
                }
                line += 1;
            }
            ';' => while chars.next_if(|c| *c != '\n').is_some() {},
            '"' => {
                let mut text = String::new();
                loop {
                    match chars.next().ok_or("a string does not end")? {
                        '"' => break,
                        '\\' => text.extend(chars.next()),
                        c => {
                            line += usize::from(c == '\n');
                            text.push(c);
                        }
                    }
                }
                tokens.push(Token::Text(text));
            }
            c if c.is_whitespace() => {}
            c => {
                let mut word = String::from(c);
                while let Some(c) = chars.next_if(|c| !c.is_whitespace() && *c != ';') {
                    word.push(c);
                }
                tokens.push(Token::Word(word));
            }
        }
    }
    if !tokens.is_empty() {
        out.push((line, tokens));
    }
    Ok(out)
}

/// The type of a literal.
#[derive(Clone, Copy)]
struct Number {
    float: bool,
    width: u32,
}

#[derive(Default)]
struct Assembler {
    ids: HashMap<String, u32>,
    /// Number types, and the type of each value.
    numbers: HashMap<u32, Number>,
    types: HashMap<u32, u32>,
    words: Vec<u32>,
}

struct Operands<'a> {
    tokens: &'a [Token],
    at: usize,
}

impl Operands<'_> {
    fn done(&self) -> bool {
        self.at == self.tokens.len()
    }
    fn word(&mut self) -> Result<&str, String> {
        self.at += 1;
        match self.tokens.get(self.at - 1) {
            Some(Token::Word(w)) => Ok(w),
            other => Err(format!("unexpected {other:?}")),
        }
    }
}

impl Assembler {
    fn id(&mut self, name: &str) -> Result<u32, String> {
        let name = name.strip_prefix('%').ok_or_else(|| format!("`{name}` is not an id"))?;
        let next = self.ids.len() as u32 + 1;
        Ok(*self.ids.entry(name.to_owned()).or_insert(next))
    }

    fn instruction(&mut self, tokens: &[Token]) -> Result<(), String> {
        let (result, rest) = match tokens {
            [Token::Word(id), Token::Word(eq), rest @ ..] if eq == "=" => (Some(id.as_str()), rest),
            _ => (None, tokens),
        };
        let [Token::Word(name), rest @ ..] = rest else { return Err("no instruction".into()) };
        let name = name.strip_prefix("Op").ok_or_else(|| format!("unknown instruction `{name}`"))?;
        let grammar = INSTRUCTION_TABLE.iter().find(|i| i.opname == name).ok_or_else(|| format!("unknown instruction `{name}`"))?;
        let op = grammar.opcode;
        let start = self.words.len();
        self.words.push(0);
        let mut o = Operands { tokens: rest, at: 0 };
        let mut ty = 0;
        for operand in grammar.operands {
            match operand.kind {
                Kind::IdResult => {
                    let id = self.id(result.ok_or("no result id")?)?;
                    self.words.push(id);
                    self.types.insert(id, ty);
                }
                Kind::IdResultType => {
                    ty = self.id(o.word()?)?;
                    self.words.push(ty);
                }
                kind => loop {
                    if o.done() && operand.quantifier != Quantifier::One {
                        break;
                    }
                    self.operand(op, kind, ty, start, &mut o)?;
                    if operand.quantifier != Quantifier::ZeroOrMore {
                        break;
                    }
                },
            }
        }
        // What an enumerant such as `Location` takes.
        while !o.done() {
            self.parameter(&mut o)?;
        }
        let made = &self.words[start..];
        match op {
            spirv::Op::TypeInt => self.numbers.insert(made[1], Number { float: false, width: made[2] }),
            spirv::Op::TypeFloat => self.numbers.insert(made[1], Number { float: true, width: made[2] }),
            _ => None,
        };
        self.words[start] = ((self.words.len() - start) as u32) << 16 | op as u32;
        Ok(())
    }

    fn operand(&mut self, op: spirv::Op, kind: Kind, ty: u32, start: usize, o: &mut Operands) -> Result<(), String> {
        match kind {
            Kind::IdRef | Kind::IdScope | Kind::IdMemorySemantics => {
                let id = self.id(o.word()?)?;
                self.words.push(id);
            }
            Kind::LiteralString => match o.tokens.get(o.at) {
                Some(Token::Text(text)) => {
                    o.at += 1;
                    self.text(text);
                }
                other => return Err(format!("{other:?} is not a string")),
            },
            Kind::LiteralInteger => self.words.push(integer(o.word()?)? as u32),
            Kind::LiteralContextDependentNumber => {
                let number = *self.numbers.get(&ty).ok_or("not a number type")?;
                self.number(o.word()?, number)?;
            }
            Kind::LiteralExtInstInteger => {
                let name = o.word()?;
                let named = |x: Option<&dyn std::fmt::Debug>| x.is_some_and(|x| format!("{x:?}") == name);
                let n = (0..256).find(|&n| {
                    named(spirv::GlslStd450Op::from_u32(n).as_ref().map(|x| x as _))
                        || named(spirv::NonsemanticShaderDebuginfo100Op::from_u32(n).as_ref().map(|x| x as _))
                        || named(spirv::NonsemanticDebugprintfOp::from_u32(n).as_ref().map(|x| x as _))
                });
                self.words.push(match n {
                    Some(n) => n,
                    None => integer(name)? as u32,
                });
            }
            Kind::PairLiteralIntegerIdRef => {
                let selector = self.words[start + 1];
                let number = self.types.get(&selector).and_then(|ty| self.numbers.get(ty));
                let number = *number.unwrap_or(&Number { float: false, width: 32 });
                self.number(o.word()?, number)?;
                let id = self.id(o.word()?)?;
                self.words.push(id);
            }
            Kind::PairIdRefLiteralInteger => {
                let id = self.id(o.word()?)?;
                self.words.push(id);
                self.words.push(integer(o.word()?)? as u32);
            }
            Kind::PairIdRefIdRef => {
                for _ in 0..2 {
                    let id = self.id(o.word()?)?;
                    self.words.push(id);
                }
            }
            _ => {
                let name = o.word()?;
                let n = enumerant(kind, name).ok_or_else(|| format!("{op:?}: `{name}` is not a {kind:?}"))?;
                self.words.push(n);
            }
        }
        Ok(())
    }

    fn parameter(&mut self, o: &mut Operands) -> Result<(), String> {
        if let Some(Token::Text(text)) = o.tokens.get(o.at) {
            o.at += 1;
            self.text(text);
            return Ok(());
        }
        let word = o.word()?;
        let n = if word.starts_with('%') {
            self.id(word)?
        } else if let Ok(n) = integer(word) {
            n as u32
        } else {
            [Kind::BuiltIn, Kind::LinkageType, Kind::FPRoundingMode, Kind::FunctionParameterAttribute]
                .into_iter()
                .find_map(|kind| enumerant(kind, word))
                .ok_or_else(|| format!("`{word}` is unexpected"))?
        };
        self.words.push(n);
        Ok(())
    }

    fn text(&mut self, text: &str) {
        let mut bytes = text.as_bytes().to_vec();
        bytes.resize(bytes.len() / 4 * 4 + 4, 0);
        self.words.extend(bytes.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())));
    }

    fn number(&mut self, text: &str, n: Number) -> Result<(), String> {
        let bits = match (n.float, n.width) {
            (false, _) => integer(text)? as u64,
            (true, 64) => float(text)?.to_bits(),
            (true, 32) => u64::from((float(text)? as f32).to_bits()),
            (true, 16) => u64::from(half::f16::from_f64(float(text)?).to_bits()),
            _ => return Err(format!("a float of {} bits", n.width)),
        };
        self.words.push(bits as u32);
        if n.width > 32 {
            self.words.push((bits >> 32) as u32);
        }
        Ok(())
    }
}

fn integer(text: &str) -> Result<i64, String> {
    let (negative, digits) = text.strip_prefix('-').map_or((false, text), |d| (true, d));
    let n = match digits.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => digits.parse(),
    };
    let n = n.map_err(|_| format!("`{text}` is not an integer"))? as i64;
    Ok(if negative { n.wrapping_neg() } else { n })
}

/// A decimal number, or a hexadecimal one such as `-0x1.8p+128`.
fn float(text: &str) -> Result<f64, String> {
    let bad = || format!("`{text}` is not a float");
    let (sign, digits) = text.strip_prefix('-').map_or((1.0, text), |d| (-1.0, d));
    let Some(hex) = digits.strip_prefix("0x") else { return text.parse().map_err(|_| bad()) };
    let (mantissa, exponent) = hex.split_once('p').ok_or_else(bad)?;
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let n = u64::from_str_radix(&format!("{whole}{fraction}"), 16).map_err(|_| bad())?;
    let exponent: i32 = exponent.parse().map_err(|_| bad())?;
    Ok(sign * n as f64 * 2f64.powi(exponent - 4 * fraction.len() as i32))
}

/// The value of an enumerant, or of several joined by `|`.
fn enumerant(kind: Kind, text: &str) -> Option<u32> {
    macro_rules! values {
        ($($name:ident),*; $($mask:ident),*) => {
            match kind {
                Kind::Dim => spirv::Dim::from_str(&format!("Dim{text}")).ok().map(|x| x as u32),
                $(Kind::$name => spirv::$name::from_str(text).ok().map(|x| x as u32),)*
                $(Kind::$mask => text.split('|').try_fold(0, |all, one| {
                    Some(all | spirv::$mask::from_name(&constant_name(one))?.bits())
                }),)*
                _ => None,
            }
        };
    }
    values!(
        SourceLanguage, ExecutionModel, AddressingModel, MemoryModel, ExecutionMode, StorageClass, ImageFormat,
        FPRoundingMode, LinkageType, AccessQualifier, FunctionParameterAttribute, Decoration, BuiltIn, Scope,
        GroupOperation, Capability;
        ImageOperands, FPFastMathMode, SelectionControl, LoopControl, FunctionControl, MemorySemantics, MemoryAccess
    )
}

/// `ConstOffset` as `CONST_OFFSET`.
fn constant_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.extend(c.to_uppercase());
    }
    out
}
