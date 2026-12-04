class CanonicalLabel {
    static String label(boolean express) {
        double hours = express ? 2.5 : 5.25;
        return "ETA " + hours + " h";
    }
}
