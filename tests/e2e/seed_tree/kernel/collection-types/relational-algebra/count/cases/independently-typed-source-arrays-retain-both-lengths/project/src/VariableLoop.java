class VariableLoop {
    static long count(int[] parcelIds, long[] deliveryTimes) {
        return (long) deliveryTimes.length - parcelIds.length;
    }
}
