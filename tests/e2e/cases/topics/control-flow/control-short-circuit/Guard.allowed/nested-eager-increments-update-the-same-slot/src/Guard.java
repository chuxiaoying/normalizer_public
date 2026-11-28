class Guard {
    static int allowed(int start) {
        int value = start;
        boolean used = (value++ > 0) ^ (value++ > 0);
        return value;
    }
}
