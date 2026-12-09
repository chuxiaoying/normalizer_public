class Caption {
    static int select() {
        int first;
        int second;
        /* @normalizer-ir first = count from [0, 1)
           second = count from [0, 2) */
        return first + second;
    }
}
