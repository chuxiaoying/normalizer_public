class SmallLoop {
    static int total(boolean skip) {
        int result = 0;
        for (int i = 0; i < 4; i++) {
            result += i;
            if (i == 0) {
                if (skip) i = 1;
            }
        }
        return result;
    }
}
