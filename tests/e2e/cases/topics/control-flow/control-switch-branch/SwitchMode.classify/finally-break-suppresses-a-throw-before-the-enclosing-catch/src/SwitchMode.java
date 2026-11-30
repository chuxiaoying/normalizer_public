class Recoverable extends RuntimeException {}
class SwitchMode {
    static int classify(int code) {
        int result = 0;
        switch (code) {
            case 1 -> {
                try {
                    try {
                        throw new Recoverable();
                    } finally {
                        result = 10;
                        break;
                    }
                } catch (Recoverable ignored) {
                    return 99;
                }
            }
            case 2 -> result = 20;
        }
        return result;
    }
}
