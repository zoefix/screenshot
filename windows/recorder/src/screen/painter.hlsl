// Draws the picture of a display: turned the right way, with the brightness of a usual display, and with the pointer.

Texture2D<float4> display : register(t0);
Texture2D<float4> shape : register(t1);

cbuffer Numbers : register(b0) {
    float4 across;    // Where a place of the result lies in the source: two factors and what to add, for x.
    float4 down;      // The same for y.
    float2 corner;    // Where the shape of the pointer begins in the result.
    float white;      // How bright white is in the source, or 0 if the colors are those of a usual display.
    float is_mask;    // Whether the shape turns around what is below it.
};

float4 cover(uint vertex : SV_VertexID) : SV_Position {
    float2 place = float2((vertex << 1) & 2, vertex & 2);
    return float4(place * float2(2, -2) + float2(-1, 1), 0, 1);
}

float3 look(float2 place) {
    float3 spot = float3(place, 1);
    float3 color = display.Load(int3(int(dot(spot, across.xyz)), int(dot(spot, down.xyz)), 0)).rgb;
    if (white > 0) {
        color = max(color, 0) / white;
        // What is brighter than white keeps its color. Only the brightest lights become white.
        float most = max(color.r, max(color.g, color.b));
        if (most > 1) {
            color = lerp(color / most, float3(1, 1, 1), saturate((most - 1) / 12));
        }
        color = color <= 0.0031308 ? color * 12.92 : 1.055 * pow(abs(color), 1 / 2.4) - 0.055;
    }
    return color;
}

float4 draw(float4 position : SV_Position) : SV_Target {
    return float4(look(floor(position.xy)), 1);
}

float4 mark(float4 position : SV_Position) : SV_Target {
    float2 place = floor(position.xy);
    float3 below = look(place);
    float4 own = shape.Load(int3(int2(place - corner), 0));
    if (is_mask <= 0) {
        return float4(lerp(below, own.rgb, own.a), 1);
    }
    if (own.a < 0.5) {
        return float4(own.rgb, 1);
    }
    uint3 turned = uint3(round(saturate(below) * 255)) ^ uint3(round(own.rgb * 255));
    return float4(float3(turned) / 255, 1);
}
