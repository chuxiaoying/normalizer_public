class CanonicalArray {
    static int digits(boolean priority) {
        int[] express = {1};
        int[] regular = {4};
        (priority ? express : regular)[0] = 7;
        return express[0] * 10 + regular[0];
    }
}
