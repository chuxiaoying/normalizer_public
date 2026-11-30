class SwitchMode {
    static int classify(int code) {
        int result = 0;
        switch (code) {
            case 1 -> {
                try {
                    try {
                        return 99;
                    } finally {
                        result = 10;
                        break;
                    }
                } finally {
                    result = result + 1;
                }
            }
            case 2 -> result = 20;
        }
        return result;
    }
}
