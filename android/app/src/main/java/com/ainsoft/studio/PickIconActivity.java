package com.ainsoft.studio;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.ImageDecoder;
import android.graphics.Paint;
import android.graphics.RectF;
import android.os.Bundle;
import android.widget.Toast;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;

/**
 * Lets the creator pick an image for the game icon. NativeActivity cannot
 * receive a picker result, so this small screen does, and leaves 192 x 192
 * raw RGBA pixels where the Rust export dialog reads them.
 */
public class PickIconActivity extends Activity {
    private static final int SIZE = 192;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (state != null) {
            return; // the picker is already open
        }
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("image/*");
        try {
            startActivityForResult(intent, 1);
        } catch (RuntimeException e) {
            fail();
            finish();
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (result == RESULT_OK && data != null && data.getData() != null) {
            try {
                save(ImageDecoder.decodeBitmap(
                        ImageDecoder.createSource(getContentResolver(), data.getData()),
                        (decoder, info, source) -> {
                            decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                            int width = info.getSize().getWidth();
                            int height = info.getSize().getHeight();
                            float scale = Math.min(1f, (float) SIZE / Math.max(width, height));
                            decoder.setTargetSize(
                                    Math.max(1, Math.round(width * scale)),
                                    Math.max(1, Math.round(height * scale)));
                        }));
            } catch (IOException | RuntimeException | OutOfMemoryError e) {
                fail();
            }
        }
        finish();
    }

    /** Fits the image into a clear square, keeping its shape. */
    private void save(Bitmap image) throws IOException {
        Bitmap square = Bitmap.createBitmap(SIZE, SIZE, Bitmap.Config.ARGB_8888);
        float scale = Math.min((float) SIZE / image.getWidth(), (float) SIZE / image.getHeight());
        float width = image.getWidth() * scale;
        float height = image.getHeight() * scale;
        float left = (SIZE - width) / 2;
        float top = (SIZE - height) / 2;
        new Canvas(square).drawBitmap(image, null,
                new RectF(left, top, left + width, top + height),
                new Paint(Paint.FILTER_BITMAP_FLAG));

        int[] pixels = new int[SIZE * SIZE];
        square.getPixels(pixels, 0, SIZE, 0, 0, SIZE, SIZE);
        byte[] rgba = new byte[pixels.length * 4];
        for (int i = 0; i < pixels.length; i++) {
            rgba[i * 4] = (byte) (pixels[i] >> 16);
            rgba[i * 4 + 1] = (byte) (pixels[i] >> 8);
            rgba[i * 4 + 2] = (byte) pixels[i];
            rgba[i * 4 + 3] = (byte) (pixels[i] >>> 24);
        }

        File folder = new File(getFilesDir(), "export");
        folder.mkdirs();
        File temp = new File(folder, "picked_icon.tmp");
        try (OutputStream out = new FileOutputStream(temp)) {
            out.write(rgba);
        }
        if (!temp.renameTo(new File(folder, "picked_icon.rgba"))) {
            throw new IOException("cannot save icon");
        }
    }

    private void fail() {
        Toast.makeText(this, "Couldn't open that image", Toast.LENGTH_LONG).show();
    }
}
