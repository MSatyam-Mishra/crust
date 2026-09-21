package dev.crust;

import android.app.NativeActivity;
import android.content.ContentValues;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.PixelFormat;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.text.InputType;
import android.util.Log;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Map;

/**
 * The activity a Crust app runs in.
 *
 * It is a plain NativeActivity (Crust draws the whole UI itself) that can also
 * open the system pickers — photos, documents, folders and the camera — and
 * hand the results back to the Rust side through {@code nativeOnPickResult}.
 *
 * Files picked from other apps are content URIs, so they are copied into this
 * app's cache directory first; Rust then sees ordinary readable paths.
 */
public class CrustActivity extends NativeActivity {
    private static final String TAG = "crust";

    /** Request kinds; these numbers are also used by the Rust side. */
    public static final int KIND_FILES = 0;
    public static final int KIND_IMAGE_CAPTURE = 1;
    public static final int KIND_VIDEO_CAPTURE = 2;
    public static final int KIND_SAVE = 3;
    public static final int KIND_DIRECTORY = 4;

    /** Bytes waiting for the user to choose where to save them. */
    private final Map<Integer, byte[]> pendingBytes = new HashMap<Integer, byte[]>();
    /** Where the camera app was asked to write its picture. */
    private final Map<Integer, Uri> captureTargets = new HashMap<Integer, Uri>();

    /** Implemented in Rust (registered with RegisterNatives). */
    private static native void nativeOnPickResult(int requestCode, String[] paths, String[] names);

    /** The keyboard is composing these characters; nothing is settled yet. */
    private static native void nativeOnComposing(String text, int cursor);
    /** The keyboard has settled on these characters. */
    private static native void nativeOnCommit(String text);
    /** Delete this many characters either side of the caret. */
    private static native void nativeOnDeleteSurrounding(int before, int after);
    /** The keyboard has stopped composing. */
    private static native void nativeOnFinishComposing();
    /** The keyboard's action button (Done, Send, Go) was pressed. */
    private static native void nativeOnEditorAction(int action);

    /**
     * An invisible view that owns the keyboard.
     *
     * A NativeActivity draws through a surface with no view to type into, so
     * text input needs a view of its own: this one takes focus, hands the
     * keyboard an {@link InputConnection}, and forwards everything the keyboard
     * does to Rust.
     */
    private CrustInputView inputView;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
    }

    /**
     * Called from Rust when a text field takes or loses focus.
     *
     * The keyboard needs a view to talk to, and a NativeActivity draws
     * straight into its window's surface, so a view added to the activity's
     * own hierarchy would paint over the app. The view therefore lives in a
     * window of its own: one transparent pixel, added only while something is
     * being typed into, and taken away again afterwards.
     */
    public void crustShowKeyboard(final boolean show) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                InputMethodManager imm =
                        (InputMethodManager) getSystemService(android.content.Context.INPUT_METHOD_SERVICE);
                if (imm == null) {
                    return;
                }
                if (show) {
                    if (inputView == null) {
                        inputView = new CrustInputView(CrustActivity.this);
                        WindowManager.LayoutParams params = new WindowManager.LayoutParams(
                                1,
                                1,
                                WindowManager.LayoutParams.TYPE_APPLICATION_PANEL,
                                WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
                                        | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE,
                                PixelFormat.TRANSPARENT);
                        params.gravity = Gravity.BOTTOM | Gravity.START;
                        params.token = getWindow().getDecorView().getWindowToken();
                        params.softInputMode = WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE;
                        try {
                            getWindowManager().addView(inputView, params);
                        } catch (Throwable t) {
                            Log.e(TAG, "could not open the text input window", t);
                            inputView = null;
                            return;
                        }
                    }
                    inputView.requestFocus();
                    imm.restartInput(inputView);
                    imm.showSoftInput(inputView, InputMethodManager.SHOW_IMPLICIT);
                } else if (inputView != null) {
                    imm.hideSoftInputFromWindow(inputView.getWindowToken(), 0);
                    try {
                        getWindowManager().removeView(inputView);
                    } catch (Throwable ignored) {
                        // Already gone.
                    }
                    inputView = null;
                }
            }
        });
    }

    /** The view the keyboard talks to. */
    private static class CrustInputView extends View {
        CrustInputView(CrustActivity activity) {
            super(activity);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo outAttrs) {
            outAttrs.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_NORMAL;
            outAttrs.imeOptions = EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_FULLSCREEN
                    | EditorInfo.IME_FLAG_NO_EXTRACT_UI;
            // Crust keeps the text itself, so the keyboard is told there is
            // nothing before or after the caret and simply reports what it does.
            outAttrs.initialSelStart = 0;
            outAttrs.initialSelEnd = 0;
            return new CrustInputConnection(this);
        }
    }

    /** Turns what the keyboard does into calls into Rust. */
    private static class CrustInputConnection extends BaseInputConnection {
        CrustInputConnection(View view) {
            // `false`: this is not a full editor, so nothing is kept on this side.
            super(view, false);
        }

        @Override
        public boolean setComposingText(CharSequence text, int newCursorPosition) {
            nativeOnComposing(text == null ? "" : text.toString(), newCursorPosition);
            return true;
        }

        @Override
        public boolean commitText(CharSequence text, int newCursorPosition) {
            nativeOnCommit(text == null ? "" : text.toString());
            return true;
        }

        @Override
        public boolean finishComposingText() {
            nativeOnFinishComposing();
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int beforeLength, int afterLength) {
            nativeOnDeleteSurrounding(beforeLength, afterLength);
            return true;
        }

        @Override
        public boolean performEditorAction(int actionCode) {
            nativeOnEditorAction(actionCode);
            return true;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            // Backspace and Enter arrive as key events from most keyboards.
            if (event.getAction() != KeyEvent.ACTION_DOWN) {
                return true;
            }
            if (event.getKeyCode() == KeyEvent.KEYCODE_DEL) {
                nativeOnDeleteSurrounding(1, 0);
                return true;
            }
            if (event.getKeyCode() == KeyEvent.KEYCODE_ENTER) {
                nativeOnEditorAction(EditorInfo.IME_ACTION_DONE);
                return true;
            }
            int unicode = event.getUnicodeChar();
            if (unicode != 0) {
                nativeOnCommit(String.valueOf((char) unicode));
                return true;
            }
            return super.sendKeyEvent(event);
        }
    }

    /** Called from Rust: opens a picker and returns through nativeOnPickResult. */
    public void crustPick(
            final int requestCode,
            final String[] mimeTypes,
            final boolean multiple,
            final int kind,
            final String fileName,
            final byte[] bytes,
            final boolean frontCamera) {
        runOnUiThread(new Runnable() {
            public void run() {
                startPicker(requestCode, mimeTypes, multiple, kind, fileName, bytes, frontCamera);
            }
        });
    }

    private void startPicker(int requestCode, String[] mimeTypes, boolean multiple, int kind, String fileName,
            byte[] bytes, boolean frontCamera) {
        try {
            Intent intent;
            switch (kind) {
                case KIND_IMAGE_CAPTURE:
                case KIND_VIDEO_CAPTURE: {
                    boolean video = kind == KIND_VIDEO_CAPTURE;
                    intent = new Intent(video ? MediaStore.ACTION_VIDEO_CAPTURE : MediaStore.ACTION_IMAGE_CAPTURE);
                    if (frontCamera) {
                        intent.putExtra("android.intent.extras.CAMERA_FACING", 1);
                        intent.putExtra("android.intent.extras.LENS_FACING_FRONT", 1);
                        intent.putExtra("android.intent.extra.USE_FRONT_CAMERA", true);
                    }
                    Uri target = createCaptureTarget(video);
                    if (target != null) {
                        captureTargets.put(requestCode, target);
                        intent.putExtra(MediaStore.EXTRA_OUTPUT, target);
                    }
                    break;
                }
                case KIND_SAVE: {
                    intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType(mimeTypes.length > 0 ? mimeTypes[0] : "*/*");
                    intent.putExtra(Intent.EXTRA_TITLE, fileName);
                    if (bytes != null) {
                        pendingBytes.put(requestCode, bytes);
                    }
                    break;
                }
                case KIND_DIRECTORY: {
                    intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
                    break;
                }
                default: {
                    intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType(mimeTypes.length == 1 ? mimeTypes[0] : "*/*");
                    if (mimeTypes.length > 1) {
                        intent.putExtra(Intent.EXTRA_MIME_TYPES, mimeTypes);
                    }
                    intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple);
                }
            }
            startActivityForResult(intent, requestCode);
        } catch (Throwable t) {
            Log.e(TAG, "could not open the picker: " + t);
            nativeOnPickResult(requestCode, new String[0], new String[0]);
        }
    }

    /** A MediaStore entry the camera app may write to (no file provider needed). */
    private Uri createCaptureTarget(boolean video) {
        try {
            String name = (video ? "crust_video_" : "crust_photo_") + System.currentTimeMillis();
            ContentValues values = new ContentValues();
            values.put(MediaStore.MediaColumns.DISPLAY_NAME, name + (video ? ".mp4" : ".jpg"));
            values.put(MediaStore.MediaColumns.MIME_TYPE, video ? "video/mp4" : "image/jpeg");
            Uri collection = video ? MediaStore.Video.Media.EXTERNAL_CONTENT_URI : MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
            return getContentResolver().insert(collection, values);
        } catch (Throwable t) {
            // Older Android versions need WRITE_EXTERNAL_STORAGE for this; the
            // camera then returns a thumbnail instead, which is handled below.
            Log.w(TAG, "camera output file unavailable: " + t);
            return null;
        }
    }

    @Override
    protected void onActivityResult(final int requestCode, final int resultCode, final Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        final Uri captureTarget = captureTargets.remove(requestCode);
        final byte[] bytes = pendingBytes.remove(requestCode);
        if (resultCode != RESULT_OK) {
            nativeOnPickResult(requestCode, new String[0], new String[0]);
            return;
        }
        // Copying can be slow, so it happens off the UI thread.
        new Thread(new Runnable() {
            public void run() {
                ArrayList<String> paths = new ArrayList<String>();
                ArrayList<String> names = new ArrayList<String>();
                try {
                    collectResults(requestCode, data, captureTarget, bytes, paths, names);
                } catch (Throwable t) {
                    Log.e(TAG, "could not read the picked files: " + t);
                }
                nativeOnPickResult(requestCode, paths.toArray(new String[0]), names.toArray(new String[0]));
            }
        }).start();
    }

    private void collectResults(int requestCode, Intent data, Uri captureTarget, byte[] bytes, ArrayList<String> paths,
            ArrayList<String> names) throws Exception {
        if (captureTarget != null) {
            copyToCache(captureTarget, paths, names);
            return;
        }
        if (data == null) {
            return;
        }
        if (data.getClipData() != null) {
            for (int i = 0; i < data.getClipData().getItemCount(); i++) {
                copyToCache(data.getClipData().getItemAt(i).getUri(), paths, names);
            }
            return;
        }
        Uri uri = data.getData();
        if (uri != null) {
            if (bytes != null) {
                // "Save as": write the bytes into the document the user chose.
                OutputStream out = getContentResolver().openOutputStream(uri);
                try {
                    out.write(bytes);
                } finally {
                    out.close();
                }
                paths.add(uri.toString());
                names.add(displayName(uri));
                return;
            }
            if (Intent.ACTION_OPEN_DOCUMENT_TREE.equals(data.getAction()) || isTreeUri(uri)) {
                // A folder is not a path; the URI is what the app can use.
                paths.add(uri.toString());
                names.add(displayName(uri));
                return;
            }
            copyToCache(uri, paths, names);
            return;
        }
        // No output file: the camera returned a thumbnail in the extras.
        if (data.getExtras() != null && data.getExtras().get("data") instanceof Bitmap) {
            Bitmap bitmap = (Bitmap) data.getExtras().get("data");
            File file = new File(cacheDirectory(), "crust_photo_" + System.currentTimeMillis() + ".jpg");
            FileOutputStream out = new FileOutputStream(file);
            try {
                bitmap.compress(Bitmap.CompressFormat.JPEG, 95, out);
            } finally {
                out.close();
            }
            paths.add(file.getAbsolutePath());
            names.add(file.getName());
        }
    }

    private boolean isTreeUri(Uri uri) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.N) {
            return false;
        }
        java.util.List<String> segments = uri.getPathSegments();
        return segments.size() >= 2 && "tree".equals(segments.get(0));
    }

    /** Copies a content URI into the cache directory and records its path. */
    private void copyToCache(Uri uri, ArrayList<String> paths, ArrayList<String> names) throws Exception {
        String name = displayName(uri);
        File file = new File(cacheDirectory(), System.currentTimeMillis() + "_" + name);
        InputStream in = getContentResolver().openInputStream(uri);
        if (in == null) {
            return;
        }
        try {
            OutputStream out = new FileOutputStream(file);
            try {
                byte[] buffer = new byte[64 * 1024];
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                }
            } finally {
                out.close();
            }
        } finally {
            in.close();
        }
        paths.add(file.getAbsolutePath());
        names.add(name);
    }

    private File cacheDirectory() {
        File dir = new File(getCacheDir(), "crust_picker");
        dir.mkdirs();
        return dir;
    }

    /** The file name a content URI advertises, with path separators removed. */
    private String displayName(Uri uri) {
        String name = null;
        try {
            Cursor cursor = getContentResolver().query(uri, new String[] { OpenableColumns.DISPLAY_NAME }, null, null, null);
            if (cursor != null) {
                try {
                    if (cursor.moveToFirst()) {
                        name = cursor.getString(0);
                    }
                } finally {
                    cursor.close();
                }
            }
        } catch (Throwable ignored) {
            // Some providers don't answer queries; fall back to the last path segment.
        }
        if (name == null) {
            name = uri.getLastPathSegment();
        }
        if (name == null) {
            name = "file";
        }
        return name.replace('/', '_').replace('\\', '_').replace(':', '_');
    }
}
