class SwitchMode {
    static int classify(boolean legacy) {
        int mode = legacy ? 1 : 2;
        int score = 0;
        switch (mode) {
            case 1:
                int adjustment = 3;
                score = adjustment;
            case 2:
                score += 7;
                break;
            default:
                return 0;
        }
        return score;
    }
}
