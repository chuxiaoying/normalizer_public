class Guard {
    static int allowed(boolean flag, int start) {
        int value = start; return flag ? ++value : value--;
    }
}
