import normalizer.intrinsics.N;
class Unavailable extends RuntimeException {}
class RiskClient { native int fetchScore(int accountId) throws Unavailable; }
class RiskService {
    @N.External private final RiskClient riskClient;
    RiskService(RiskClient riskClient) { this.riskClient = riskClient; }
    int riskScore(int accountId) {
        try {
            int score = riskClient.fetchScore(accountId);
            int booked = score < 0 ? 2 : 4;
            return booked - booked;
        } catch (Unavailable ignored) { return 7; }
    }
}
class Beans { static final RiskService ENTRY = new RiskService(new RiskClient()); }
