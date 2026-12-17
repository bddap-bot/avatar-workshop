Shader "Hidden/AvatarWorkshop/Lighting"
{
    Properties
    {
        _Columns ("Columns", Float) = 1
        _Rows ("Rows", Float) = 1
        _Lod ("Lod", Float) = 0
        [NoScaleOffset]_Unassigned ("Cubemap", Cube) = "" { }
    }
    SubShader
    {
        Pass
        {
            Tags { "LightMode" = "ForwardBase" }
            Cull Off
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #pragma multi_compile_fwdbase
            #include "UnityCG.cginc"
            #include "Lighting.cginc"

            float _Columns;
            float _Rows;
            float _Lod;
            // Declared as Poiyomi declares its reflection and clear coat fallbacks and its cube map, and read as each reads
            // it: a material naming no cubemap leaves it unassigned.
            UNITY_DECLARE_TEXCUBE(_Unassigned);
            float4 _Unassigned_HDR;
            SamplerState sampler_linear_clamp;

            struct v2f
            {
                float4 pos : SV_POSITION;
                float2 uv : TEXCOORD0;
            };

            v2f vert(appdata_base v)
            {
                v2f o;
                o.pos = UnityObjectToClipPos(v.vertex);
                o.uv = v.texcoord.xy;
                return o;
            }

            float4 frag(v2f i) : SV_Target
            {
                int column = (int)floor(i.uv.x * _Columns);
                int row = (int)floor(i.uv.y * _Rows);
                if (row == 0)
                {
                    if (column == 0) return _LightColor0;
                    if (column == 1) return unity_SHAr;
                    if (column == 2) return unity_SHAg;
                    if (column == 3) return unity_SHAb;
                    if (column == 4) return unity_SHBr;
                    if (column == 5) return unity_SHBg;
                    if (column == 6) return unity_SHBb;
                    if (column == 7) return unity_SHC;
                    if (column == 8)
                    {
                        float width, height, levels;
                        unity_SpecCube0.GetDimensions(0, width, height, levels);
                        return float4(width, height, levels, 0);
                    }
                    if (column == 9)
                    {
                        float width, height, levels;
                        _Unassigned.GetDimensions(0, width, height, levels);
                        return float4(width, height, levels, 0);
                    }
                    if (column == 10) return _Unassigned_HDR;
                    if (column == 11) return UNITY_SAMPLE_TEXCUBE_LOD(_Unassigned, float3(0, 0, 1), 0);
                    if (column == 12)
                    {
                        float3 read = lerp(_Unassigned.SampleLevel(sampler_linear_clamp, float3(0, 0, 1), 0).rgb, _Unassigned.SampleLevel(sampler_linear_clamp, float3(0, 0, 1), 1).rgb, 0.5);
                        return float4(DecodeHDR(float4(read, 1), _Unassigned_HDR), 1);
                    }
                    return 0;
                }
                float longitude = ((column + 0.5) / _Columns - 0.5) * UNITY_TWO_PI;
                float latitude = ((row - 0.5) / (_Rows - 1) - 0.5) * UNITY_PI;
                float3 dir = float3(sin(longitude) * cos(latitude), sin(latitude), cos(longitude) * cos(latitude));
                half4 c = UNITY_SAMPLE_TEXCUBE_LOD(unity_SpecCube0, dir, _Lod);
                return float4(DecodeHDR(c, unity_SpecCube0_HDR), 1);
            }
            ENDCG
        }
    }
}
