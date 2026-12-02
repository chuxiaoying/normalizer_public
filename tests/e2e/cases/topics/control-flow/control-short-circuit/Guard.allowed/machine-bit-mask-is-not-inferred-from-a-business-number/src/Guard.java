class Guard {
    static boolean allowed(int value) {
        int lowBits = value & 7;
        int remainder = value % 8;
        return lowBits == (remainder < 0 ? remainder + 8 : remainder);
    }
}
