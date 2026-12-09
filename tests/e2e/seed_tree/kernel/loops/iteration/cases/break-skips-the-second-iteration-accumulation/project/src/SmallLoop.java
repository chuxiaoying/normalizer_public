class SmallLoop {
    static int total() {
        int offset = 0;
        for (int i = 0; i < 3; i++, offset += i) {
            if (i == 1) break;
        }
        return offset;
    }
}
