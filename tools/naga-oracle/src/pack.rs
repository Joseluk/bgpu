//! Reads Blood's `bind.Pack` format into serde types: LEB128 varints (zigzag when signed), one raw
//! byte for `u8` and `bool`, little-endian floats, and everything else in declaration order.

use serde::de::{self, DeserializeSeed, IntoDeserializer, Visitor};
use std::fmt;

#[derive(Debug)]
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
impl de::Error for Error {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        Error(msg.to_string())
    }
}

pub struct Unpack<'a> {
    bytes: &'a [u8],
    at: usize,
}

pub fn unpack<'a, T: de::Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, Error> {
    let mut u = Unpack { bytes, at: 0 };
    let value = T::deserialize(&mut u).map_err(|e| Error(format!("{e}, near byte {}", u.at)))?;
    if u.at != bytes.len() {
        return Err(Error(format!("{} bytes left over at {}", bytes.len() - u.at, u.at)));
    }
    Ok(value)
}

impl<'a> Unpack<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.bytes.len());
        let end = end.ok_or_else(|| Error("input ends early".into()))?;
        let s = &self.bytes[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn byte(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    fn varint(&mut self) -> Result<u64, Error> {
        let (mut n, mut shift) = (0u64, 0);
        loop {
            let b = self.byte()?;
            if shift > 63 {
                return Err(Error("varint too long".into()));
            }
            n |= u64::from(b & 127) << shift;
            if b < 128 {
                return Ok(n);
            }
            shift += 7;
        }
    }
    fn signed(&mut self) -> Result<i64, Error> {
        let n = self.varint()?;
        Ok((n >> 1) as i64 ^ -((n & 1) as i64))
    }
}

macro_rules! numbers {
    ($($de:ident $visit:ident $ty:ty = $read:ident),*) => {$(
        fn $de<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
            let n = self.$read()?;
            v.$visit(<$ty>::try_from(n).map_err(|_| Error(format!("{n} does not fit")))?)
        }
    )*};
}

impl<'a> de::Deserializer<'a> for &mut Unpack<'a> {
    type Error = Error;

    numbers! {
        deserialize_u8 visit_u8 u8 = byte, deserialize_u16 visit_u16 u16 = varint,
        deserialize_u32 visit_u32 u32 = varint, deserialize_u64 visit_u64 u64 = varint,
        deserialize_i8 visit_i8 i8 = signed, deserialize_i16 visit_i16 i16 = signed,
        deserialize_i32 visit_i32 i32 = signed, deserialize_i64 visit_i64 i64 = signed
    }

    fn deserialize_bool<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
        match self.byte()? {
            0 => v.visit_bool(false),
            1 => v.visit_bool(true),
            b => Err(Error(format!("{b} is not a bool"))),
        }
    }
    fn deserialize_f32<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_f32(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn deserialize_f64<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_f64(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn deserialize_str<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
        let n = self.varint()? as usize;
        let s = std::str::from_utf8(self.take(n)?).map_err(|e| Error(e.to_string()))?;
        v.visit_borrowed_str(s)
    }
    fn deserialize_string<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
        self.deserialize_str(v)
    }
    fn deserialize_option<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
        match self.byte()? {
            0 => v.visit_none(),
            1 => v.visit_some(self),
            b => Err(Error(format!("{b} is not an option tag"))),
        }
    }
    fn deserialize_unit<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_unit()
    }
    fn deserialize_unit_struct<V: Visitor<'a>>(self, _: &'static str, v: V) -> Result<V::Value, Error> {
        v.visit_unit()
    }
    fn deserialize_newtype_struct<V: Visitor<'a>>(self, _: &'static str, v: V) -> Result<V::Value, Error> {
        v.visit_newtype_struct(self)
    }
    fn deserialize_seq<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
        let left = self.varint()? as usize;
        v.visit_seq(Items { from: self, left })
    }
    fn deserialize_map<V: Visitor<'a>>(self, v: V) -> Result<V::Value, Error> {
        let left = self.varint()? as usize;
        v.visit_map(Items { from: self, left })
    }
    fn deserialize_tuple<V: Visitor<'a>>(self, left: usize, v: V) -> Result<V::Value, Error> {
        v.visit_seq(Items { from: self, left })
    }
    fn deserialize_tuple_struct<V: Visitor<'a>>(self, _: &'static str, n: usize, v: V) -> Result<V::Value, Error> {
        self.deserialize_tuple(n, v)
    }
    fn deserialize_struct<V: Visitor<'a>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, Error> {
        self.deserialize_tuple(fields.len(), v)
    }
    fn deserialize_enum<V: Visitor<'a>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, Error> {
        v.visit_enum(self)
    }
    fn is_human_readable(&self) -> bool {
        false
    }
    fn deserialize_any<V: Visitor<'a>>(self, _: V) -> Result<V::Value, Error> {
        Err(Error("the format does not describe itself".into()))
    }
    serde::forward_to_deserialize_any! { <W: Visitor<'a>> char bytes byte_buf identifier ignored_any }
}

struct Items<'b, 'a> {
    from: &'b mut Unpack<'a>,
    left: usize,
}

impl<'a> de::SeqAccess<'a> for Items<'_, 'a> {
    type Error = Error;
    fn next_element_seed<T: DeserializeSeed<'a>>(&mut self, seed: T) -> Result<Option<T::Value>, Error> {
        if self.left == 0 {
            return Ok(None);
        }
        self.left -= 1;
        seed.deserialize(&mut *self.from).map(Some)
    }
}

impl<'a> de::MapAccess<'a> for Items<'_, 'a> {
    type Error = Error;
    fn next_key_seed<K: DeserializeSeed<'a>>(&mut self, seed: K) -> Result<Option<K::Value>, Error> {
        de::SeqAccess::next_element_seed(self, seed)
    }
    fn next_value_seed<T: DeserializeSeed<'a>>(&mut self, seed: T) -> Result<T::Value, Error> {
        seed.deserialize(&mut *self.from)
    }
}

impl<'a> de::EnumAccess<'a> for &mut Unpack<'a> {
    type Error = Error;
    type Variant = Self;
    fn variant_seed<T: DeserializeSeed<'a>>(self, seed: T) -> Result<(T::Value, Self), Error> {
        let ix = self.varint()? as u32;
        let value = seed.deserialize(IntoDeserializer::<Error>::into_deserializer(ix))?;
        Ok((value, self))
    }
}

impl<'a> de::VariantAccess<'a> for &mut Unpack<'a> {
    type Error = Error;
    fn unit_variant(self) -> Result<(), Error> {
        Ok(())
    }
    fn newtype_variant_seed<T: DeserializeSeed<'a>>(self, seed: T) -> Result<T::Value, Error> {
        seed.deserialize(self)
    }
    fn tuple_variant<V: Visitor<'a>>(self, n: usize, v: V) -> Result<V::Value, Error> {
        de::Deserializer::deserialize_tuple(self, n, v)
    }
    fn struct_variant<V: Visitor<'a>>(self, fields: &'static [&'static str], v: V) -> Result<V::Value, Error> {
        de::Deserializer::deserialize_tuple(self, fields.len(), v)
    }
}
