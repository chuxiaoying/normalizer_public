class SmallLoop {
    static int total(boolean includeExtras) {
        int result = 0;
        int count = includeExtras ? 4 : 2;
        for (int i = 0; ; i++) {
            result += i + 1;
            if (i + 1 == count) break;
        }
        return result;
    }
}
