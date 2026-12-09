import normalizer.intrinsics.N;

class Caption {
    static int select(int value) {
        int count = 0;
        /* @normalizer-ir count += N.invented(value) */
        return count;
    }
}
