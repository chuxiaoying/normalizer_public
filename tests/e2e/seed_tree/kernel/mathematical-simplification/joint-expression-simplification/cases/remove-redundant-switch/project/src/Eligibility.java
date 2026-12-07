class Eligibility {
    static boolean eligible(int score, boolean preferred) {
        boolean active = score >= 60;
        return preferred ? active : score > 59;
    }
}
