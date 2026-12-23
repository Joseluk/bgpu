# bgpu-player

Plays traces: lists of all that a program asked a device for, with the data it wrote. They tell what a program
did when it is not at hand, or on a machine that is not yours. bgpu and wgpu write the same format, so this plays
what either of them wrote, and so does wgpu's own player.

## Writing a trace

Give the device a folder that exists:

```blood
let device = adapter.request_device(trace: .Directory("trace"))?
```

`trace.ron` has the actions, and beside it there is a file for each write and each shader. All of it is there
even if the program dies, as a submission is written down before the driver gets it. bgpu's examples do it if
`WGPU_TRACE` is set to a folder.

A trace costs time and space while it is written. Without one, a call only looks at whether there is one.

## Playing it

```console
$ blood build bgpu_player.main -o bgpu-player
$ ./bgpu-player trace
412 actions, 3 frames
$ ./bgpu-player trace frame.rgba
```

It plays on the API that the trace was made with, or on the one in `WGPU_BACKEND`. `WGPU_ADAPTER_NAME` chooses the
adapter by a part of its name. It prints every error with
the number of its action. It opens no window: what was drawn for a surface goes to textures, and the last frame can
be written to a file. If `WGPU_TRACE` is set it writes a trace of what it plays, which should be the same one.

## What a trace cannot have

- That an acceleration structure was compacted, that a device was destroyed, and anything of another device.
- What was wrong: commands that failed are written down with their error, and not played.
- `LoadOp.DontCare`. It is written as `Load`.
- Commands of the native API, for programs that mix them with bgpu.

Shaders in GLSL and SPIR-V are written as WGSL if they can be, since a file does not say how it was read.
