class BatchSizes {
    static int uniqueLength(int[] active, int[] backup, int[] reserve) {
        if (active.length == backup.length || active.length == reserve.length) {
            throw new IllegalArgumentException();
        }
        return active.length;
    }
}
