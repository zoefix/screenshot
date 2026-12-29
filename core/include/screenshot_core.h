// The pixel side of the shared core. Control calls go through UniFFI instead.
//
// Pixels are 8 bits per channel, BGRA in memory, premultiplied, top row first. Input images are borrowed for the
// duration of a call and never kept. Every function is safe to call from any thread, catches its own panics and
// checks its arguments.

#ifndef SCREENSHOT_CORE_H
#define SCREENSHOT_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define SC_ABI_VERSION 1

typedef struct {
    const uint8_t *data;
    size_t width;
    size_t height;
    size_t stride;
} ScImage;

typedef struct {
    uint8_t *data;
    size_t width;
    size_t height;
    size_t stride;
} ScImageMut;

// Memory allocated by the core. Give it back with sc_buffer_free, exactly once.
typedef struct {
    uint8_t *data;
    size_t length;
    size_t capacity;
} ScBuffer;

typedef struct {
    int32_t x;
    int32_t y;
    int32_t width;
    int32_t height;
} ScRect;

typedef int32_t ScStatus;
#define SC_OK 0
#define SC_INVALID_ARGUMENT 1
#define SC_ENCODING_FAILED 2
#define SC_PANICKED 3

uint32_t sc_abi_version(void);
void sc_buffer_free(ScBuffer buffer);

// Look: rounded corners, shadow and backdrop around an image. Lengths are points.

typedef struct {
    double position; // 0 to 1
    uint8_t red;
    uint8_t green;
    uint8_t blue;
    uint8_t alpha;
} ScColorStop;

typedef struct {
    double scale;            // pixels per point
    double corner_radius;    // the system's continuous curve; 0 keeps square corners
    bool content_is_shaped;  // the content's own alpha has the corners already; corner_radius then shapes only the shadow
    double shadow_sigma;     // standard deviation of the Gaussian
    double shadow_offset_y;  // positive is down
    double shadow_opacity;   // black; 0 means no shadow
    double padding_top;
    double padding_left;
    double padding_bottom;
    double padding_right;
    const ScColorStop *stops; // no stops: transparent; one: solid; more: linear gradient
    size_t stop_count;
    double gradient_angle;    // degrees clockwise; 0 runs left to right, 90 top to bottom
    ScImage backdrop;         // used instead of the stops when data is not NULL; scaled to cover the canvas
} ScLook;

// Size of the finished image, in pixels.
ScStatus sc_look_size(size_t content_width, size_t content_height, const ScLook *look, size_t *width, size_t *height);

// Draws the finished image into output, which must have the size sc_look_size returned.
ScStatus sc_look_render(const ScImage *content, const ScLook *look, const ScImageMut *output);

// Encoders.

typedef struct {
    const uint8_t *icc_profile; // NULL for none
    size_t icc_length;
    double pixels_per_point;    // written as the physical resolution (72 dpi per point); 0 leaves it out
    uint8_t effort;             // 1 (fastest) to 9 (smallest)
} ScPngOptions;

// Encodes image, or the finished look of it when look is not NULL, without ever holding the finished image in memory.
ScStatus sc_png_encode(const ScImage *image, const ScLook *look, const ScPngOptions *options, ScBuffer *png);

typedef struct {
    const uint8_t *icc_profile;
    size_t icc_length;
    float quality;  // 0 to 100, ignored when lossless
    bool lossless;
} ScWebpOptions;

ScStatus sc_webp_encode(const ScImage *image, const ScWebpOptions *options, ScBuffer *webp);

// Elements: finds buttons, fields, cards and other boxes in a picture of the screen.

typedef struct ScElements ScElements;

// Analyses the picture and keeps only the edges found, not the picture. NULL when the arguments are invalid.
ScElements *sc_elements_create(const ScImage *screen, double scale);

// Writes the boxes around a pixel, smallest first, all inside bounds, and returns how many there are (at most capacity).
size_t sc_elements_at(const ScElements *elements, int32_t x, int32_t y, ScRect bounds, ScRect *rects, size_t capacity);

void sc_elements_free(ScElements *elements);

#endif
