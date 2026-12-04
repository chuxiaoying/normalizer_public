import normalizer.intrinsics.N;

class RiskUnavailable extends RuntimeException {}
class RiskPort { native int score(int accountId) throws RiskUnavailable; }
class Pass {
    @N.External final RiskPort port;
    Pass(RiskPort port) { this.port = port; }

    boolean read(int accountId) {
        int score = port.score(accountId);
        return score >= score;
    }
}
class Beans { static final Pass ENTRY = new Pass(new RiskPort()); }
