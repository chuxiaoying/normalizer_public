public final class Batch {
    public static int firstId(boolean expedited) {
        final Integer offset;
        if (expedited) offset = 1;
        else offset = 0;
        int[] decisions = {17, 29};
        decisions[offset] = 41;
        return decisions[1];
    }
}
