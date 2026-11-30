class Recoverable extends RuntimeException {}
class SmallLoop {
    static int total() {
        try {
            throw new Recoverable();
        } catch (Recoverable failure) {
            int sum = 0;
            int i = 1;
            while (i < 4) {
                sum = sum + i;
                i = i + 1;
            }
            return sum;
        }
    }
}
