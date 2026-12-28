package com.davandr.risuscompanion;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

public final class RisusActivity extends NativeActivity {
    private static final int REQUEST_IMPORT = 7401;
    private static final int REQUEST_EXPORT = 7402;
    private static final int MAX_IMPORT_BYTES = 5 * 1024 * 1024;

    private static final String STATE_PENDING_EXPORT_CONTENTS = "pending_export_contents";
    private static final String STATE_SHARE_AFTER_EXPORT = "share_after_export";

    private byte[] pendingExportContents;
    private boolean shareAfterExport;

    private static native void nativeOnImport(int status, byte[] contents, String detail);
    private static native void nativeOnExport(int status, String detail);

    public void requestImport() {
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("application/json");
                startActivityForResult(intent, REQUEST_IMPORT);
            } catch (RuntimeException error) {
                nativeOnImport(-1, null, error.getMessage() == null ? error.toString() : error.getMessage());
            }
        });
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        if (savedInstanceState != null) {
            pendingExportContents = savedInstanceState.getByteArray(STATE_PENDING_EXPORT_CONTENTS);
            shareAfterExport = savedInstanceState.getBoolean(STATE_SHARE_AFTER_EXPORT, false);
        }
    }

    @Override
    protected void onSaveInstanceState(Bundle outState) {
        if (pendingExportContents != null) {
            outState.putByteArray(STATE_PENDING_EXPORT_CONTENTS, pendingExportContents);
            outState.putBoolean(STATE_SHARE_AFTER_EXPORT, shareAfterExport);
        }
        super.onSaveInstanceState(outState);
    }

    public void requestExport(byte[] contents, String fileName, boolean share) {
        runOnUiThread(() -> {
            pendingExportContents = contents;
            shareAfterExport = share;
            try {
                Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("application/json");
                intent.putExtra(Intent.EXTRA_TITLE, fileName);
                startActivityForResult(intent, REQUEST_EXPORT);
            } catch (RuntimeException error) {
                clearPendingExport();
                nativeOnExport(-1, error.getMessage() == null ? error.toString() : error.getMessage());
            }
        });
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQUEST_IMPORT) {
            handleImport(resultCode, data);
        } else if (requestCode == REQUEST_EXPORT) {
            handleExport(resultCode, data);
        }
    }

    private void handleImport(int resultCode, Intent data) {
        if (resultCode != RESULT_OK || data == null || data.getData() == null) {
            nativeOnImport(0, null, "");
            return;
        }
        try (InputStream input = getContentResolver().openInputStream(data.getData())) {
            if (input == null) {
                throw new IllegalStateException("El proveedor no abrió el archivo seleccionado.");
            }
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            int total = 0;
            int read;
            while ((read = input.read(buffer)) != -1) {
                total += read;
                if (total > MAX_IMPORT_BYTES) {
                    throw new IllegalArgumentException("El archivo supera el límite de 5 MiB.");
                }
                output.write(buffer, 0, read);
            }
            nativeOnImport(1, output.toByteArray(), "");
        } catch (Exception error) {
            nativeOnImport(-1, null, error.getMessage() == null ? error.toString() : error.getMessage());
        }
    }

    private void handleExport(int resultCode, Intent data) {
        if (resultCode != RESULT_OK || data == null || data.getData() == null) {
            clearPendingExport();
            nativeOnExport(0, "");
            return;
        }
        Uri destination = data.getData();
        try (OutputStream output = getContentResolver().openOutputStream(destination, "wt")) {
            if (output == null) {
                throw new IllegalStateException("El proveedor no abrió el archivo de destino.");
            }
            if (pendingExportContents == null) {
                throw new IllegalStateException("No hay contenido pendiente para exportar.");
            }
            output.write(pendingExportContents);
            output.flush();
            boolean shouldShare = shareAfterExport;
            clearPendingExport();
            if (shouldShare) {
                shareDocument(destination);
            }
            nativeOnExport(1, "");
        } catch (Exception error) {
            clearPendingExport();
            nativeOnExport(-1, error.getMessage() == null ? error.toString() : error.getMessage());
        }
    }

    private void shareDocument(Uri document) {
        Intent send = new Intent(Intent.ACTION_SEND);
        send.setType("application/json");
        send.putExtra(Intent.EXTRA_STREAM, document);
        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        send.setClipData(ClipData.newRawUri("Risus Companion JSON", document));
        startActivity(Intent.createChooser(send, "Compartir ficha JSON"));
    }

    private void clearPendingExport() {
        pendingExportContents = null;
        shareAfterExport = false;
    }
}
