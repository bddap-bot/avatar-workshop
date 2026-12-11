Shader "Hidden/AvatarWorkshop/ShaderTime"
{
    SubShader
    {
        Pass
        {
            Cull Off
            ZTest Always
            ZWrite Off
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #pragma target 3.5
            #include "UnityCG.cginc"

            float4 vert(uint id : SV_VertexID) : SV_POSITION
            {
                float2 corner = float2((id << 1) & 2, id & 2);
                return float4(corner * 2 - 1, 0.5, 1);
            }

            float4 frag() : SV_Target
            {
                return float4(_Time.y, 1, 0, 1);
            }
            ENDCG
        }
    }
}
