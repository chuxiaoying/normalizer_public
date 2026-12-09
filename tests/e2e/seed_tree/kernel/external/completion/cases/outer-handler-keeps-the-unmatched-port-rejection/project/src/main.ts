class ReadUnavailable {}
class RequestDenied extends Error {}

interface Service {
    /**
     * @N rejects ReadUnavailable
     * @N rejects RequestDenied
     */
    read(): Promise<number>;
}

/** @N external */
declare const service: Service;

export async function run(): Promise<number> {
    try {
        try {
            return await service.read();
        } catch (failure) {
            if (failure instanceof ReadUnavailable) {
                return -1;
            }
            throw failure;
        }
    } catch (failure) {
        return -2;
    }
}
