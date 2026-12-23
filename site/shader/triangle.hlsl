struct Out {
    float4 position : SV_Position;
    float3 color : LOC0;
};

struct VertexOutput_vs_main {
    float3 color : LOC0;
    float4 position : SV_Position;
};

struct FragmentInput_fs_main {
    float3 color_1 : LOC0;
    float4 position_1 : SV_Position;
};

typedef float2 ret_Constructarray3_float2_[3];
ret_Constructarray3_float2_ Constructarray3_float2_(float2 arg0, float2 arg1, float2 arg2) {
    float2 ret[3] = { arg0, arg1, arg2 };
    return ret;
}

typedef float3 ret_Constructarray3_float3_[3];
ret_Constructarray3_float3_ Constructarray3_float3_(float3 arg0, float3 arg1, float3 arg2) {
    float3 ret[3] = { arg0, arg1, arg2 };
    return ret;
}

Out ConstructOut(float4 arg0, float3 arg1) {
    Out ret = (Out)0;
    ret.position = arg0;
    ret.color = arg1;
    return ret;
}

VertexOutput_vs_main vs_main(uint i : SV_VertexID)
{
    float2 corners[3] = Constructarray3_float2_(float2(0.0, 0.9), float2(-0.8, -0.7), float2(0.9, -0.5));
    float3 colors[3] = Constructarray3_float3_(float3(1.0, 0.1, 0.0), float3(0.0, 1.0, 0.2), float3(0.2, 0.0, 1.0));
    const Out out_ = ConstructOut(float4(corners[min(uint(i), 2u)], 0.0, 1.0), colors[min(uint(i), 2u)]);
    const VertexOutput_vs_main out_1 = { out_.color, out_.position };
    return out_1;
}

float4 fs_main(FragmentInput_fs_main fragmentinput_fs_main) : SV_Target0
{
    Out in_ = { float4(fragmentinput_fs_main.position_1.xyz, 1.0 / fragmentinput_fs_main.position_1.w), fragmentinput_fs_main.color_1 };
    return float4(in_.color, 1.0);
}
