class Entry {
    static int read(boolean currentBatch) {
        Object shipment = currentBatch ? new int[] {11, 22} : "single parcel";
        if (shipment instanceof int[]) return 2;
        return 1;
    }
}
