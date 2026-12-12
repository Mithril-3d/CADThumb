#ifndef CADTHUMB_FFI_H
#define CADTHUMB_FFI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
    uint8_t *pixels;
    size_t len;
    uint32_t width;
    uint32_t height;
} CadThumbImage;

/**
 * Renders a thumbnail for the UTF-8 file path at `path` into an RGBA8888 buffer.
 * Returns 0 on success, non-zero on error.
 * Caller must release `out_image` with `cadthumb_free_image` when this returns 0.
 */
int32_t cadthumb_render_file(const char *path, uint32_t size, CadThumbImage *out_image);

/**
 * Frees the pixel buffer previously returned by `cadthumb_render_file`.
 */
void cadthumb_free_image(CadThumbImage image);

/**
 * Renders the built-in sample CAD bracket mesh to PNG bytes for live UI preview.
 * Returns 0 on success. Caller must free `*out_png` with `cadthumb_free_bytes`.
 */
int32_t cadthumb_render_preview_png(
    uint32_t size,
    uint8_t r,
    uint8_t g,
    uint8_t b,
    uint32_t bg_style,
    uint8_t bg_r,
    uint8_t bg_g,
    uint8_t bg_b,
    uint8_t **out_png,
    size_t *out_len
);

/**
 * Frees a byte buffer allocated by `cadthumb_render_preview_png`.
 */
void cadthumb_free_bytes(uint8_t *ptr, size_t len);

#ifdef __cplusplus
}
#endif

#endif /* CADTHUMB_FFI_H */
