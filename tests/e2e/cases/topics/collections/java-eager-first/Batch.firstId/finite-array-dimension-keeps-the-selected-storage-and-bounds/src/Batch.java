class Batch {
    static int firstId(boolean wide) {
        int capacity = wide ? 2 : 1;
        int[] slots = new int[capacity];
        int[] alias = slots;
        try {
            alias[1] = 9;
            return slots[1];
        } catch (ArrayIndexOutOfBoundsException absent) {
            return -1;
        }
    }
}
