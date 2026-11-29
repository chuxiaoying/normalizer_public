class Bound {
    static boolean safe(int[] values) {
        int count = values.length;
        return count < 3 ? false : true;
    }
}
