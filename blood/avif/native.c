#include <avif/avif.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

static avifResult prepare(avifImage *image, const uint8_t *rgba, avifRGBImage *rgb) {
    image->colorPrimaries = AVIF_COLOR_PRIMARIES_BT709;
    image->transferCharacteristics = AVIF_TRANSFER_CHARACTERISTICS_SRGB;
    image->matrixCoefficients = AVIF_MATRIX_COEFFICIENTS_BT601;
    image->yuvRange = AVIF_RANGE_FULL;
    avifRGBImageSetDefaults(rgb, image);
    rgb->ignoreAlpha = AVIF_TRUE;
    rgb->rowBytes = image->width * 4;
    rgb->pixels = (uint8_t *)rgba;
    return avifImageRGBToYUV(image, rgb);
}

int64_t openhome_avif_encode(const uint8_t *rgba, size_t length, uint32_t width, uint32_t height,
                             int32_t speed, int32_t quality, uint8_t *out, size_t capacity) {
    if (width == 0 || height == 0 || length != (size_t)width * height * 4) return -1;
    avifImage *image = avifImageCreate(width, height, 8, AVIF_PIXEL_FORMAT_YUV420);
    avifEncoder *encoder = avifEncoderCreate();
    avifRWData data = AVIF_DATA_EMPTY;
    avifRGBImage rgb;
    int64_t written = -1;
    if (image && encoder && prepare(image, rgba, &rgb) == AVIF_RESULT_OK) {
        encoder->codecChoice = AVIF_CODEC_CHOICE_AOM;
        encoder->maxThreads = 1;
        encoder->speed = speed;
        encoder->quality = quality;
        if (avifEncoderWrite(encoder, image, &data) == AVIF_RESULT_OK && data.size > 0 && data.size <= capacity) {
            memcpy(out, data.data, data.size);
            written = (int64_t)data.size;
        }
    }
    avifRWDataFree(&data);
    if (encoder) avifEncoderDestroy(encoder);
    if (image) avifImageDestroy(image);
    return written;
}

static avifResult read_pixels(avifDecoder *decoder, const uint8_t *bytes, size_t length, uint8_t *rgba,
                              size_t capacity, uint32_t *size) {
    avifResult result = avifDecoderSetIOMemory(decoder, bytes, length);
    if (result == AVIF_RESULT_OK) result = avifDecoderParse(decoder);
    if (result != AVIF_RESULT_OK) return result;
    size[0] = decoder->image->width;
    size[1] = decoder->image->height;
    if (capacity == 0) return AVIF_RESULT_OK;
    if (capacity != (size_t)size[0] * size[1] * 4) return AVIF_RESULT_INVALID_ARGUMENT;
    result = avifDecoderNextImage(decoder);
    if (result != AVIF_RESULT_OK) return result;
    avifRGBImage rgb;
    avifRGBImageSetDefaults(&rgb, decoder->image);
    rgb.depth = 8;
    rgb.rowBytes = size[0] * 4;
    rgb.pixels = rgba;
    return avifImageYUVToRGB(decoder->image, &rgb);
}

int32_t openhome_avif_decode(const uint8_t *bytes, size_t length, uint8_t *rgba, size_t capacity,
                             uint32_t *size, size_t size_length) {
    if (size_length != 2) return -1;
    avifDecoder *decoder = avifDecoderCreate();
    if (!decoder) return -1;
    avifResult result = read_pixels(decoder, bytes, length, rgba, capacity, size);
    avifDecoderDestroy(decoder);
    return result == AVIF_RESULT_OK ? 0 : -1;
}
