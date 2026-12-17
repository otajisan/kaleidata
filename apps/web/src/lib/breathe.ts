/**
 * Lets the page handle events and draw, to split long work on the UI thread.
 * Not `setTimeout`, which browsers slow down to one call a second in a
 * background tab.
 */
export function breathe(): Promise<void> {
	return new Promise((resolve) => {
		const { port1, port2 } = new MessageChannel();
		port1.onmessage = () => {
			port1.close();
			resolve();
		};
		port2.postMessage(null);
	});
}
