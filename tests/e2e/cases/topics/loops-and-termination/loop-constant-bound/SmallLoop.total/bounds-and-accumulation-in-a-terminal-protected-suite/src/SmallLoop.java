class SmallLoop {
    static int total() {
        int audits = 0;
        try {
            int sum = 0;
            int i = 1;
            while (i < 4) {
                sum = sum + i;
                i = i + 1;
            }
            return sum;
        } finally {
            audits = audits + 1;
        }
    }
}
