# Metal on iOS (experimental)

The app presents a triangle in a UIKit view using bgpu. The host owns the view.
Blood creates the Metal instance, requests an adapter, configures the surface,
submits the draw and checks the presentation status.

On an Apple Silicon Mac with Blood 0.0.26, Xcode and an installed iOS simulator
runtime, run this from the repository root.

```sh
bash tools/ios.sh --run
```

This builds and links both arm64 targets. It creates a temporary iPhone simulator,
checks that bgpu rejects an ordinary `UIView`, presents one frame in a Metal view
and removes the temporary simulator on exit. Omit `--run` to build only.
The device build is unsigned. Running on an iPhone requires signing in Xcode.

## Using an existing app

1. Give your `UIView` subclass a `+layerClass` that returns `CAMetalLayer.class`.
   [main.m](main.m) shows the UIKit host.
2. On the main thread, pass the live view pointer to Blood as a borrowed handle.
   Use `.UiKit` as the display and `.UiKit { ui_view: address }` as the window.
   [triangle.blood](triangle.blood) shows the complete draw.
3. Request the limits your shaders need. Simulator may expose fewer inter-stage
   variables than the WebGPU defaults. This triangle needs none, so the example
   caps its device request at the limits the adapter reports.
4. Configure the surface in pixels. Use FIFO presentation. Keep the view alive
   until the surface is closed. For an animation, keep the GPU objects between
   frames and reconfigure when the drawable size changes.

The example targets iOS 17.4 or newer with the Blood arm64 targets. It does not
supply an iOS window or event loop for `bgpu_window`. Check the
[Metal notes](../bgpu/metal.md#experimental-uikit-surfaces) for feature limits.
A simulator result does not establish support across physical devices.
