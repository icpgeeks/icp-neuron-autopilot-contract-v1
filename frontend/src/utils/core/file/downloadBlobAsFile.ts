export function downloadFileFromUrl(url: string, filename: string): void {
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    try {
        link.click();
    } finally {
        link.remove();
    }
}

export function downloadBlobAsFile(blob: Blob, filename: string): void {
    const url = window.URL.createObjectURL(blob);
    try {
        downloadFileFromUrl(url, filename);
    } finally {
        // Give the browser a turn to consume the download URL.
        window.setTimeout(() => window.URL.revokeObjectURL(url), 0);
    }
}
