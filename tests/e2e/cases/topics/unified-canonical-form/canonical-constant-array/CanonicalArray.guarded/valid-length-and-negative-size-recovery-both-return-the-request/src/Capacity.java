class Capacity {
    static int checkedLength(int requested) {
        try {
            int[] slots = new int[requested];
            return slots.length;
        } catch (NegativeArraySizeException invalid) {
            return requested;
        }
    }
}
