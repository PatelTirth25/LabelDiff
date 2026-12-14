import { BrowserMultiFormatOneDReader } from '@zxing/browser';
import { BarcodeFormat, DecodeHintType } from '@zxing/library';

export function readRetailBarcode(
	stream: MediaStream,
	preview: HTMLVideoElement,
	onDetected: (code: string, stop: () => void) => void
) {
	const formats = [BarcodeFormat.EAN_8, BarcodeFormat.EAN_13, BarcodeFormat.UPC_A, BarcodeFormat.ITF];
	const reader = new BrowserMultiFormatOneDReader(new Map([[DecodeHintType.POSSIBLE_FORMATS, formats]]));
	return reader.decodeFromStream(stream, preview, (result, _, controls) => {
		if (!result) return;
		const code = result.getText();
		if (result.getBarcodeFormat() === BarcodeFormat.ITF && code.length !== 14) return;
		onDetected(code, () => controls.stop());
	});
}
