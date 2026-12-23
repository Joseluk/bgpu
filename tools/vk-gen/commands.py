"""Vulkan's functions: the C calls, and the tables of function pointers with a method for each function."""

VOID = ("name", "c_void")

# Success is not one code for these: they fail on an error and answer the code otherwise.
STATUS = {
    "vkWaitForFences", "vkWaitSemaphores", "vkGetFenceStatus", "vkGetEventStatus", "vkAcquireNextImageKHR",
    "vkAcquireNextImage2KHR", "vkQueuePresentKHR", "vkGetQueryPoolResults", "vkCreateGraphicsPipelines",
    "vkCreateComputePipelines", "vkCreateRayTracingPipelinesKHR", "vkCreateRayTracingPipelinesNV",
    "vkCreateExecutionGraphPipelinesAMDX", "vkCreateShadersEXT", "vkWaitForPresentKHR", "vkGetSwapchainStatusKHR",
    "vkDeferredOperationJoinKHR", "vkGetDeferredOperationResultKHR", "vkAcquireFullScreenExclusiveModeEXT",
    "vkBuildAccelerationStructuresKHR", "vkBuildMicromapsEXT", "vkCopyAccelerationStructureKHR",
    "vkCopyAccelerationStructureToMemoryKHR", "vkCopyMemoryToAccelerationStructureKHR", "vkCopyMicromapEXT",
    "vkCopyMicromapToMemoryEXT", "vkCopyMemoryToMicromapEXT",
}

# Arrays the names and counts do not give away, with their length.
ARRAYS = {
    ("vkAllocateDescriptorSets", "p_descriptor_sets"): "allocate_info.descriptor_set_count",
    ("vkAllocateCommandBuffers", "p_command_buffers"): "allocate_info.command_buffer_count",
    ("vkGetAccelerationStructureBuildSizesKHR", "p_max_primitive_counts"): "build_info.geometry_count",
    ("vkCmdSetFragmentShadingRateKHR", "combiner_ops"): "2",
    ("vkCmdSetFragmentShadingRateEnumNV", "combiner_ops"): "2",
    ("vkCmdSetBlendConstants", "blend_constants"): "4",
}
# Parameters that stay a plain pointer: null means something, or the array has its own stride.
POINTERS = {
    ("vkCmdBindVertexBuffers2", "p_sizes"), ("vkCmdBindVertexBuffers2", "p_strides"),
    ("vkCmdBindTransformFeedbackBuffersEXT", "p_sizes"), ("vkCmdBeginTransformFeedbackEXT", "p_counter_buffers"),
    ("vkCmdBeginTransformFeedbackEXT", "p_counter_buffer_offsets"), ("vkCmdEndTransformFeedbackEXT", "p_counter_buffers"),
    ("vkCmdEndTransformFeedbackEXT", "p_counter_buffer_offsets"), ("vkCmdBindShadersEXT", "p_shaders"),
    ("vkCmdDrawMultiEXT", "p_vertex_info"), ("vkCmdDrawMultiIndexedEXT", "p_index_info"),
    ("vkCmdDrawMultiIndexedEXT", "p_vertex_offset"), ("vkGetDeviceFaultInfoEXT", "p_fault_info"),
    ("vkCmdSetSampleMaskEXT", "p_sample_mask"), ("vkGetPipelinePropertiesEXT", "p_pipeline_properties"),
    ("vkGetDeviceSubpassShadingMaxWorkgroupSizeHUAWEI", "p_max_workgroup_size"),
}
SINGLE = {("vkGetCalibratedTimestampsKHR", "p_max_deviation"), ("vkQueueSignalReleaseImageANDROID", "p_native_fence_fd")}


class Param:
    """How one C parameter crosses: `kind` is value, in, out, slice, slice_out, count, enum_count or enum."""

    def __init__(self, name, ty, kind, counted=None):
        self.name, self.ty, self.kind, self.counted = name, ty, kind, counted


def is_count(name):
    return name.endswith("_count") or name.endswith("counter_buffer_count")


def classify(ash, function):
    params, _ = ash.functions[function]
    out = []
    count = None
    last = len(params) - 1
    for i, (name, ty) in enumerate(params):
        kind = "value"
        counted = None
        if ty[0] != "ptr":
            if is_count(name) and i < last and any(t[0] == "ptr" and t[1] != VOID for _, t in params[i + 1:]):
                count = name
        elif (function, name) in POINTERS or name == "p_allocator" or ty[1] == ("name", "c_char"):
            pass
        elif (function, name) in ARRAYS:
            kind, counted = ("slice_out" if ty[2] else "slice"), ARRAYS[function, name]
        elif ty[2] and i == last - 1 and params[last][1][0] == "ptr" and params[last][1][2] and (name.endswith("_count") or name.endswith("_size")):
            kind = "enum_count"
        elif out and out[-1].kind == "enum_count":
            kind = "enum"
        elif ty[1] == VOID:
            pass
        elif count and (function, name) not in SINGLE:
            kind, counted = ("slice_out" if ty[2] else "slice"), count
        elif ty[2]:
            kind = "out"
        elif ty[1][0] == "name" and ty[1][1] in ash.structs:
            kind = "in"
        out.append(Param(name, ty, kind, counted))
    # A count whose arrays all became slices is their length; any other stays a parameter.
    for p in out:
        users = [q for q in out if q.counted == p.name]
        if users and not any((function, q.name) in POINTERS for q in out):
            p.kind = "count"
    return out


def service(ash, names):
    """One op for each function, as one service. An enumeration has a second op, which asks only for the count."""
    lines = []
    for function in ash.functions:
        params, result = classify(ash, function), ash.functions[function][1]
        spelled = [spell_op(names, p) for p in params]
        ret = f" -> {names.type(result)}" if result else ""
        op = names.snake(function[2:])
        lines.append(f"    @indirect fn {op}({', '.join(['fp: u64', *spelled])}){ret}")
        if params and params[-1].kind == "enum":
            spelled[-1] = "nothing: Ptr"
            lines.append(f"    @indirect fn {op}_count({', '.join(['fp: u64', *spelled])}){ret}")
    head = "/// Every Vulkan function as a C call through `fp`. The tables call these; so may you, with an address of your own.\n" \
           "pub shareable extern service Vk {\n"
    return [head + "\n".join(lines) + "\n}"]


def plain(name):
    for prefix in ("pp_", "p_"):
        if name.startswith(prefix):
            return name[len(prefix):]
    return name


def spell_op(names, p):
    name = names.field(plain(p.name))
    inner = p.ty[1] if p.ty[0] == "ptr" else None
    if p.kind in ("value", "count"):
        return f"{name}: {names.type(p.ty)}"
    if p.kind == "in":
        return f"{name}: {names.type(inner)}"
    if p.kind in ("out", "enum_count"):
        return f"mut {name}: {names.type(inner)}"
    mut = "mut " if p.kind in ("enum", "slice_out") else ""
    return f"@ptr {mut}{name}: [{names.element(inner)}]"


def tables(ash, names):
    for extension, level, version, functions in ash.groups:
        if extension is None:
            continue
        vendor, module = extension
        title = "".join(w[:1].upper() + w[1:] for w in f"{vendor}_{module}".split("_") if w)
        title = names.of(title + level) if level == "Device" else title + level
        yield from table(ash, names, title, level, [("", functions)], f"VK_{vendor.upper()}_{module.strip('_')}")
    for level in ("Entry", "Instance", "Device"):
        core = [(v, f) for e, l, v, f in ash.groups if e is None and l == level]
        yield from table(ash, names, level, level, core, "Vulkan itself")


HANDLES = {"Instance": "InstanceHandle", "Device": "DeviceHandle", "Entry": None}


def table(ash, names, title, level, versions, of):
    core = title == level
    handle = HANDLES[level]
    fields = [(method(f, of), c, t) for _, fs in versions for f, c, t in fs]
    out = [f"/// The {level.lower()}-level functions of {of}: an address each, zero for one that is missing.\n{"" if core else "@derive(Copy) "}pub struct {title} {{"]
    if handle:
        out.append(f"    pub handle: {handle} = {handle} {{}}")
    out.append("    /// Passed to every function that takes an allocator.\n    pub allocator: AllocationCallbacksPtr = AllocationCallbacksPtr {}")
    if level == "Entry":
        out.append("    pub library: u64 = 0")
    if core and level != "Device":
        out.append("    pub get_instance_proc_addr: u64 = 0")
    out += [f"    pub {f}_fp: u64 = 0" for f, _, _ in fields]
    out.append("}")
    out.append(loader(title, level, versions, of, core))
    items = ["\n".join(out)]
    items += [wrapper(ash, names, title, handle, f, c, t) for f, c, t in fields]
    return items


def method(field, of):
    """A field's name without the vendor suffix an extension's functions end in, as ash names its methods."""
    if of == "Vulkan itself":
        return field
    suffix = "_" + of.split("_")[1].lower()
    return field.removesuffix(suffix)


def loader(title, level, versions, of, core):
    lines = []
    if core and level == "Entry":
        # The first version of Vulkan has no `vkEnumerateInstanceVersion`, so nothing in the table for 1.1 is required.
        for version, functions in versions:
            for f, c, _ in functions:
                lines.append(f'    t.{f}_fp = l.{"get" if version == "1_0" else "find"}(c"{c}")')
        return (f"pub fn Entry.fill(mut t: Entry, mut l: Lookup) needs {{ Vk }} {{\n" + "\n".join(lines) + "\n}")
    if core:
        for version, functions in versions:
            pad = "    "
            if version != "1_0":
                lines.append(f"    if api_version >= API_VERSION_{version} {{")
                pad = "        "
            lines += [f'{pad}t.{f}_fp = l.get(c"{c}")' for f, c, _ in functions]
            if version != "1_0":
                lines.append("    }")
        body = "\n".join(lines)
        if level == "Instance":
            args = "entry: Entry, handle: InstanceHandle, api_version: u32"
            look, first = "Lookup.instance(entry.get_instance_proc_addr, handle)", "handle, get_instance_proc_addr: entry.get_instance_proc_addr"
        else:
            args = "instance: Instance, handle: DeviceHandle, api_version: u32"
            look, first = "Lookup.device(instance.get_device_proc_addr_fp, handle)", "handle"
        fill = f"{level}.fill(mut t, mut l, api_version)"
        return (f"/// Loads the {level.lower()}-level functions of `api_version`; fails if one of them is missing.\n"
                f"pub fn {level}.load({args}) -> {level} needs {{ Vk }} fails {{ LoadError }} {{\n"
                f"    let l = {look}\n    let t = {level} {{ {first} }}\n    {fill}\n    l.finish()?\n    t\n}}\n"
                f"/// Loads what is there and leaves the rest at zero.\n"
                f"pub fn {level}.load_partial({args}) -> {level} needs {{ Vk }} {{\n"
                f"    let l = {look}\n    let t = {level} {{ {first} }}\n    {fill}\n    t\n}}\n"
                f"priv fn {level}.fill(mut t: {level}, mut l: Lookup, api_version: u32) needs {{ Vk }} {{\n{body}\n}}")
    body = "\n".join(f'    t.{method(f, of)}_fp = l.get(c"{c}")' for _, fs in versions for f, c, _ in fs)
    if level == "Instance":
        args, look, call = "instance: Instance", "Lookup.instance(instance.get_instance_proc_addr, instance.handle)", "instance"
        handle = "instance.handle"
    else:
        args, look, call = "instance: Instance, device: DeviceHandle", "Lookup.device(instance.get_device_proc_addr_fp, device)", "instance, device"
        handle = "device"
    return (f"/// Loads the functions of {of}; fails if one is missing, as when the extension is not enabled.\n"
            f"pub fn {title}.load({args}) -> {title} needs {{ Vk }} fails {{ LoadError }} {{\n"
            f"    let l = {look}\n    let t = {title}.fill(mut l, {handle})\n    l.finish()?\n    t\n}}\n"
            f"/// Loads what is there and leaves the rest at zero, for an extension whose functions depend on others.\n"
            f"pub fn {title}.load_partial({args}) -> {title} needs {{ Vk }} {{\n"
            f"    let l = {look}\n    {title}.fill(mut l, {handle})\n}}\n"
            f"pub fn {title}.fill(mut l: Lookup, handle: {'InstanceHandle' if level == 'Instance' else 'DeviceHandle'}) -> {title} needs {{ Vk }} {{\n"
            f"    let t = {title} {{ handle }}\n{body}\n    t\n}}")


def wrapper(ash, names, title, handle, field, c_name, function):
    result = ash.functions[function][1]
    params = classify(ash, function)
    op = "Vk." + names.snake(function[2:])
    args, before, passed, returned, returned_types, requires = [], [], [f"self_.{field}_fp"], [], [], []
    first_of = {}
    for i, p in enumerate(params):
        name = names.field(plain(p.name))
        inner = p.ty[1] if p.ty[0] == "ptr" else None
        if i == 0 and handle and p.ty == ("name", {"InstanceHandle": "Instance", "DeviceHandle": "Device"}[handle]):
            passed.append("self_.handle")
        elif p.name == "p_allocator":
            passed.append("self_.allocator")
        elif p.kind == "count":
            uses = [q for q in params if q.counted == p.name]
            lead = names.field(plain(uses[0].name))
            width = names.type(p.ty)
            passed.append(f"{lead}.len()" + ("" if width == "u64" else f".to_{width}()"))
            requires += [f"{names.field(plain(q.name))}.len() == {lead}.len()" for q in uses[1:]]
        elif p.kind == "value" or p.kind == "in":
            args.append(f"{name}: {names.type(p.ty if p.kind == 'value' else inner)}")
            passed.append(name)
        elif p.kind in ("slice", "slice_out"):
            mut = "mut " if p.kind == "slice_out" else ""
            args.append(f"{mut}{name}: [{names.element(inner)}]")
            passed.append(mut + name)
            if (function, p.name) in ARRAYS:
                requires.append(f"{name}.len() == {p.counted}{'.to_u64()' if '.' in p.counted else ''}")
            elif not any(q.kind == "count" and q.name == p.counted for q in params):
                requires.append(f"{name}.len() == {names.field(p.counted)}.to_u64()")
        elif p.kind == "out" and inner[0] == "name" and inner[1] in ash.structs and any(f == "p_next" for f, _ in ash.structs[inner[1]]):
            args.append(f"mut {name}: {names.type(inner)}")
            passed.append(f"mut {name}")
        elif p.kind == "out":
            before.append(f"    let {name}: {names.type(inner)} = {names.default(inner)}")
            passed.append(f"mut {name}")
            returned.append(name)
            returned_types.append(names.type(inner))
    fallible = result == ("name", "Result")
    enum = params[-1] if params and params[-1].kind == "enum" else None
    body = list(before)
    if fallible:
        body.insert(0, f"    if self_.{field}_fp == 0 {{ fail Error.missing() }}")
    if enum:
        element = names.element(enum.ty[1])
        width = names.type(params[-2].ty[1])
        to = "" if width == "u64" else ".to_u64()"
        fill = "0" if element in ("u8", "u32", "u64") else f"{element} {{}}"
        call = ", ".join(passed)
        body += [
            "    loop {",
            f"        let n: {width} = 0",
            f"        {'Error.check(' if fallible else ''}{op}_count({call}, mut n, Ptr {{}}){')?' if fallible else ''}",
            f"        let out: Vec<{element}> = Vec.filled(n{to}, {fill})",
        ]
        if fallible:
            body += [
                f"        let result = {op}({call}, mut n, mut out)",
                "        // The list grew between the two calls: ask again.",
                "        if result == VkResult.INCOMPLETE { continue }",
                "        Error.check(result)?",
            ]
        else:
            body.append(f"        {op}({call}, mut n, mut out)")
        body += [f"        out.truncate(n{to})", "        break out", "    }"]
        ret = f"Vec<{element}>"
    else:
        call = f"{op}({', '.join(passed)})"
        status = fallible and function in STATUS
        if fallible and status:
            body.append(f"    let result = {call}\n    if result.raw < 0 {{ fail Error {{ result }} }}")
            returned.append("result")
            returned_types.append("VkResult")
        elif fallible:
            body.append(f"    Error.check({call})?")
        elif result:
            assert not returned, function
            body.append(f"    {call}")
            returned_types.append(names.type(result))
        else:
            body.append(f"    {call}")
        if returned:
            body.append("    " + (returned[0] if len(returned) == 1 else f"({', '.join(returned)})"))
        ret = returned_types[0] if len(returned_types) == 1 else f"({', '.join(returned_types)})" if returned_types else ""
    head = f"pub fn {title}.{field}({', '.join([f'self_: {title}', *args])})"
    if ret:
        head += f" -> {ret}"
    head += " needs { Vk }"
    if fallible:
        head += " fails { Error }"
    if requires:
        head += " requires " + " && ".join(requires)
    return f"/// `{c_name}`.\n{head} {{\n" + "\n".join(body) + "\n}"
