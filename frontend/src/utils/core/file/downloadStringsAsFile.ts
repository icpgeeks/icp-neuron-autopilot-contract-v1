import {downloadBlobAsFile} from './downloadBlobAsFile';

/**
 * Creates a file from an array of strings and triggers a download in the browser.
 * @param lines - Array of strings to write to the file.
 * @param filename - Name of the file to download (default: 'download.txt').
 * @param fileType - MIME type of the file (default: 'text/plain').
 */
export function downloadStringsAsFile(lines: Array<string>, filename: string = 'download.txt', fileType: string = 'text/plain'): void {
    try {
        // Convert the array of strings into a single string (e.g., join with newlines)
        const content = lines.join('\n');

        // Create a Blob with the content
        const blob = new Blob([content], {type: fileType});

        downloadBlobAsFile(blob, filename);
    } catch (error) {
        console.error('Error creating or downloading file:', error);
    }
}
