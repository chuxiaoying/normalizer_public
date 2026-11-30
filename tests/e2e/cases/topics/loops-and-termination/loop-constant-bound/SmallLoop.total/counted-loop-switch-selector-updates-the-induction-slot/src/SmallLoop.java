class SmallLoop {
    static int total() {
        int sum = 0;
        for (int i = 0; i < 3; i++) {
            switch (++i) {
                case 1: sum += 3; break;
                case 2: sum += 6; break;
                default: sum += 9;
            }
        }
        return sum;
    }
}
