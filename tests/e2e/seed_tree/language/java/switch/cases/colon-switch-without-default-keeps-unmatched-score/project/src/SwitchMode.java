class SwitchMode {
    static int classify(boolean priority, boolean configured) {
        int mode = priority ? 1 : (configured ? 2 : 9);
        int score = 4;
        switch (mode) {
            case 1:
                score += 7;
            case 2:
                score += 3;
                break;
        }
        return score;
    }
}
