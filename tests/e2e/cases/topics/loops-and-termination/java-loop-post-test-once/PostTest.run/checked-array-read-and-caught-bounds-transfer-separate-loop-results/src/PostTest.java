class PostTest {
    static int run() {
        return 100 * read(0) + 10 * read(1) + read(2);
    }

    static int read(int index) {
        int[] values = { 4, 5 };
        int[] alias = values;
        int result = 0;
        do {
            try {
                result = alias[index];
            } catch (ArrayIndexOutOfBoundsException ignored) {
                result = 3;
                continue;
            }
            result += 2;
        } while (false);
        return result;
    }
}
