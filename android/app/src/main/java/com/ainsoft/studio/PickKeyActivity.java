package com.ainsoft.studio;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.widget.Toast;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Lets the creator pick a signing key backup. The file stays encrypted:
 * it is only copied to where the Rust export dialog reads it.
 */
public class PickKeyActivity extends Activity {
    private static final int LIMIT = 64 * 1024;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (state != null) {
            return; // the picker is already open
        }
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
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
            try (InputStream in = getContentResolver().openInputStream(data.getData())) {
                save(in);
            } catch (IOException | RuntimeException e) {
                fail();
            }
        }
        finish();
    }

    private void save(InputStream in) throws IOException {
        File folder = new File(getFilesDir(), "export");
        folder.mkdirs();
        File temp = new File(folder, "picked_key.tmp");
        try (OutputStream out = new FileOutputStream(temp)) {
            byte[] buffer = new byte[4096];
            int total = 0;
            int read;
            while ((read = in.read(buffer)) != -1) {
                total += read;
                if (total > LIMIT) {
                    throw new IOException("too large");
                }
                out.write(buffer, 0, read);
            }
        }
        if (!temp.renameTo(new File(folder, "picked_key.ainkey"))) {
            throw new IOException("cannot save backup");
        }
    }

    private void fail() {
        Toast.makeText(this, "Couldn't open that file", Toast.LENGTH_LONG).show();
    }
}
