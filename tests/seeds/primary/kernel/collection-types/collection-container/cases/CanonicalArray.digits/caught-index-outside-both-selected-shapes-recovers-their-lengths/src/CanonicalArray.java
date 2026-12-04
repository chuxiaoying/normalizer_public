class CanonicalArray {
    static int digits(boolean compact) {
        int[] shortBatch = {7};
        int[] longBatch = {2, 4};
        int[] batch = compact ? shortBatch : longBatch;
        try {
            return batch[2];
        } catch (ArrayIndexOutOfBoundsException outOfBatch) {
            return batch.length;
        }
    }
}
