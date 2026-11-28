class Guard {
    static boolean allowed() {
        int value = 0; return (value++ == 0) & (value++ == 1);
    }
}
