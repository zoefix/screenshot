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

#define SC_ABI_VERSION 2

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
    ScImage stamp;            // drawn over everything else when data is not NULL, such as a line of text
    size_t stamp_left;        // where the stamp begins on the canvas, in pixels; all of it has to lie there
    size_t stamp_top;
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

// The box of the line of text at a pixel, for a highlighter that follows it. False when there is no text.
bool sc_text_line_at(const ScImage *screen, double scale, int32_t x, int32_t y, ScRect *line);

// How many pixels to the left, up, right and down look like the one at x, y, for the ruler. tolerance is the largest
// difference in any channel. False when the pixel is outside of the image.
bool sc_reach_at(const ScImage *screen, int32_t x, int32_t y, uint8_t tolerance, int32_t reach[4]);

// Redaction: makes a part of an image unreadable for good.

#define SC_REDACT_PIXELATE 0
#define SC_REDACT_BLUR 1
#define SC_REDACT_FILL 2

typedef struct {
    int32_t mode;
    double strength;  // 0 to 1; even 0 leaves no text of normal size readable
    double scale;     // pixels per point
    uint64_t seed;    // disturbs the pixelation; the same seed gives the same result
    uint32_t color;   // 0xRRGGBB, for SC_REDACT_FILL
} ScRedaction;

// Overwrites the area, clipped to the image. Only pixels inside of the area have an influence on the result.
ScStatus sc_redact(const ScImageMut *image, ScRect area, const ScRedaction *redaction);

// Long captures: pictures of an area that scrolls become one long image. Its pixels are in a file, not in memory.

typedef struct ScStitcher ScStitcher;

#define SC_STITCH_APPENDED 0   // there was something new at the end
#define SC_STITCH_UNCHANGED 1  // nothing moved, or it went back over what is there already
#define SC_STITCH_LOST 2       // no overlap to rely on: the picture was left out, and the next ones may fit again
#define SC_STITCH_FULL 3       // the long image has reached the greatest length

typedef struct {
    int32_t result;
    size_t length;     // of the long image so far, in pixels along the direction of scrolling
    size_t position;   // where the last picture that fitted begins in it
} ScStitchStep;

// path names an empty file that belongs to the stitcher from now on, in UTF-8. All pictures have the given size.
// NULL when the arguments are invalid or the file cannot be used.
ScStitcher *sc_stitcher_create(const char *path, size_t width, size_t height, bool horizontal, double scale);
ScStatus sc_stitcher_add(ScStitcher *stitcher, const ScImage *picture, ScStitchStep *step);

// Puts the parts that did not scroll back in their places and lends the long image, until sc_stitcher_free.
ScStatus sc_stitcher_finish(ScStitcher *stitcher, ScImage *image);
void sc_stitcher_free(ScStitcher *stitcher);

// Animations: pictures that follow each other become a GIF, WebP or APNG. Only what changes from picture to picture is
// written. The file is handed over piece by piece, so it never has to fit into memory.

typedef struct ScAnimation ScAnimation;

#define SC_ANIMATION_GIF 0
#define SC_ANIMATION_WEBP 1
#define SC_ANIMATION_APNG 2

// Takes the next bytes of the file. Returns false when they cannot be kept, which ends the animation.
typedef bool (*ScWrite)(void *context, const uint8_t *bytes, size_t length);

// quality goes from 0 to 1 and means tolerated differences for GIF and WebP, colors and dithering for GIF, the
// compression for WebP, and nothing for APNG, which is lossless. The animation repeats forever. NULL when the arguments
// are invalid.
ScAnimation *sc_animation_create(int32_t format, size_t width, size_t height, double quality, ScWrite write, void *context);

// Adds a picture of the given size in sRGB, which is to stay for a number of milliseconds.
ScStatus sc_animation_add(ScAnimation *animation, const ScImage *picture, uint32_t milliseconds);

// Writes what is left. Fails when there is no picture. Nothing can be added afterwards.
ScStatus sc_animation_finish(ScAnimation *animation);
void sc_animation_free(ScAnimation *animation);

// Translation: what text on a screen looks like, and the screen without it. Lines are the boxes that reading the text has
// found, in pixels. They may be a little too large, too small or off.

typedef struct {
    uint32_t color;       // of the letters, 0xRRGGBB
    uint32_t background;  // behind them, on average
    double weight;        // of a font that looks like it: 400 is regular, 500 medium, 600 semibold, 700 bold
    double height;        // of capital letters, or of the whole character in Chinese, Japanese and Korean, in pixels
    bool is_monospaced;
    ScRect ink;           // the smallest box around everything that is drawn there
} ScTextLook;

// False when there is no text to be seen in the box. is_dense says that most of the line is Chinese, Japanese or Korean.
bool sc_text_look(const ScImage *screen, ScRect line, double scale, bool is_dense, ScTextLook *look);

#define SC_ERASED_NOTHING 0   // there was no text to be seen, and nothing has changed
#define SC_ERASED_FLAT 1      // one color behind it
#define SC_ERASED_GRADIENT 2  // colors that change evenly
#define SC_ERASED_TEXTURE 3   // a photo or a pattern, which had to be made up

// Replaces the letters in all of the boxes by what seems to be behind them. Lines under the text, borders and icons
// stay. Writes one of the values above for each box.
ScStatus sc_erase_text(const ScImageMut *image, const ScRect *lines, size_t count, double scale, int32_t *results);

#endif
