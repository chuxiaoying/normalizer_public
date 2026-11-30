class PostTest {
    static int run(boolean skip) {
        int total = 0;
        do {
            if (skip) continue;
            for (int i = 0; i < 4; i++) {
                if (i == 1) continue;
                total += i;
            }
        } while (false);
        return total;
    }
}
