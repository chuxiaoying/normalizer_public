class Batch {
    static int firstId(boolean build) {
        int slots = build ? 2 : -1;
        if (!build) return 7;
        return new int[slots].length;
    }
}
