# wgpu's validation tests

Where each test of wgpu's `tests/tests/wgpu-validation` is. A `.calls` file runs on `wgpu-core` and on `bgpu-core`, and
their answers, errors and calls to the back end have to be the same, which is more than the tests ask for. So a test that
is there has no other. The rest are unit tests: `V` is `pkg/bgpu/validation_tests.blood`, `B` is
`pkg/bgpu/bgpu_tests.blood` and `D` is `pkg/bgpu-core/device_tests.blood`.

| File | Tests | Where |
| --- | --- | --- |
| `noop.rs` | `device_is_not_available_by_default`, `device_is_available_when_requested` | `adapters.calls` |
| | `device_and_buffers`, `write_buffer_with_readback` | V |
| | `draw_indirect_with_indirect_validation` | `passes.calls` |
| `util.rs` | all 5, about staging belts | V, B |
| `limit_buckets.rs` | all 11 | `buckets.calls`, and V for GPUs that are not software |
| `api/adapter.rs` | `request_device_returns_device_with_core_features_and_limits` | `adapters.calls` |
| `api/binding_arrays.rs` | both | `bindings.calls` |
| `api/buffer.rs` | `destroyed_buffer` | `encoder.calls` |
| | `index_buffer_usage_requires_unrestricted_index_buffer` | `downlevel.calls` |
| `api/buffer_mapping.rs` | those of zeros, parts, and what is not mapped | V, `buffers.calls` |
| | `map_async_on_invalid_buffer_calls_callback`, `map_async_pending_when_device_destroyed` | V |
| | `overlapping_mut_binding`, `unmap_while_visible`, `destroy_while_visible`, `destroy_device_while_visible` | none: 1 |
| | `concurrent_mapping_and_unmapping` | none: 2 |
| `api/buffer_slice.rs` | all 4 | none: 3 |
| `api/command_buffer_actions.rs` | the 6 of `map_buffer_on_submit` | V, B |
| | the 3 of `on_submitted_work_done` | V, and none for the order of callbacks: 4 |
| `api/cooperative_matrix.rs` | `shader_configuration_must_be_reported` | V |
| `api/device.rs` | `recursive_uncaptured_error` | none: 4 |
| `api/encoding.rs` | `encoding_error_contains_label_of_encoder` | `encoder.calls` |
| | `as_hal` | `interop.calls` |
| | `mix_apis_wgpu_then_hal`, `mix_apis_hal_then_wgpu` | none: 5 |
| `api/error_scopes.rs` | `basic` | B, and every line of every `.calls` file |
| | `multi_threaded_scopes` | V |
| | `pop_out_of_order` | D |
| | `drop_automatically_pops`, `drop_during_unwind` | none: 6 |
| `api/experimental.rs` | all 4 | `adapters.calls`, `buckets.calls` |
| `api/external_texture.rs` | all 4 | `external.calls` |
| `api/immediates.rs` | those of compute passes | `compute.calls` |
| | those of render passes and bundles | `passes.calls` |
| `api/inlined_size.rs` | `inlined_size_limit` | `pipelines.calls` |
| `api/instance.rs` | `multi_instance` | V |
| | those of `request_adapter_error` | `adapters.calls`, D |
| `api/late_binding_size.rs` | both | `compute.calls`, `passes.calls` |
| `api/mesh_shader.rs` | all 6 | `mesh.calls` |
| `api/overrides.rs` | all 3 | `pipelines.calls` |
| `api/pipeline_layout.rs` | `reject_bind_group_layouts_over_max_bind_groups` | `pipelines.calls` |
| `api/ray_tracing_invocation_reorder.rs` | both | `rays.calls` |
| `api/ray_tracing_pipeline.rs` | all 4 | `rays.calls` |
| `api/render_bundle.rs` | all 6 | `passes.calls`, and B for code that draws in either |
| `api/render_pipeline.rs` | all 3 | `pipelines.calls` |
| `api/texture.rs` | `transient_invalid_storeop` | `passes.calls` |
| | the other 23 | `planar.calls` |
| `api/trace_rays_indirect.rs` | all 7 | `rays.calls` |

What has no test, because in `bgpu` it cannot happen or ends the program:

1. `read_mapped` and `write_mapped` copy, so nobody is left with a view of memory that is no longer mapped.
2. A call that maps or unmaps has the lock of the device from its start to its end.
3. There are no slices of buffers: calls take an offset and a size.
4. There are no callbacks. `map_status`, `is_done` and `take_errors` are asked instead.
5. To mix native commands with others stops the program, as wgpu's panic does, and a test cannot go on after that.
6. A scope is `linear`: a program that does not end it does not compile, and there is no unwinding.
