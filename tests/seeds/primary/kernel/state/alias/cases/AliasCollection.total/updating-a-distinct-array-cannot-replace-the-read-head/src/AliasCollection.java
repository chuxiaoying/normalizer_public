class AliasCollection {
    static int total(int[] left, int[] right) {
        if (left != right && left.length > 0) left[0] = 7;
        return right[0];
    }
}
