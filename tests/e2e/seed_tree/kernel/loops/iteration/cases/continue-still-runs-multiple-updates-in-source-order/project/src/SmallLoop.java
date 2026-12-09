class SmallLoop {
    static int total() {
        int sum = 0;
        for (int i = 0, offset = 0; i < 3; i++, offset += i) {
            if (i == 1) continue;
            sum += offset;
        }
        return sum;
    }
}
