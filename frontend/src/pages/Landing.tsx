import { useNavigate } from "react-router-dom";
import Button from "../components/Button";
import { Icon } from "../components/Icon";

export default function Landing() {
  const navigate = useNavigate();
  return (
    <div className="min-h-screen bg-gradient-to-b from-orange-50 to-orange-100 flex flex-col">
      {/* Navigation */}
      <header className="bg-orange-100/80 backdrop-blur-sm border-b border-orange-200/50 fixed top-0 left-0 right-0 z-50 px-6 py-4 flex items-center justify-between max-w-7xl mx-auto">
        <div className="flex items-center gap-3">
          <div className="grid h-9 w-9 shrink-0 place-items-center rounded-lg bg-orange-600 text-white">
            <Icon name="briefcase" className="h-5 w-5 text-white" />
          </div>
          <div>
            <p className="font-bold text-xl text-orange-900">LeadGen</p>
            <p className="text-sm text-orange-500">Opportunity workspace</p>
          </div>
        </div>
        <nav className="hidden md:flex items-center gap-6">
          <a href="#features" className="text-orange-600 hover:text-orange-900 transition-colors font-medium">Features</a>
          <a href="#how-it-works" className="text-orange-600 hover:text-orange-900 transition-colors font-medium">How It Works</a>
          <a href="#why-choose" className="text-orange-600 hover:text-orange-900 transition-colors font-medium">Why Choose</a>
        </nav>
        <div className="flex items-center gap-3">
          <Button
            variant="orange-outline"
            size="sm"
            onClick={() => navigate("/login")}
            className="flex items-center gap-2"
          >
            Sign In
          </Button>
          <Button
            variant="orange"
            size="sm"
            onClick={() => navigate("/login")}
            className="flex items-center gap-2"
          >
            Get Started
          </Button>
          <Button
            variant="orange-outline"
            size="sm"
            onClick={() => navigate("/login")}
            className="flex items-center gap-2"
          >
            Start
          </Button>
          <Button
            variant="orange"
            size="sm"
            onClick={() => navigate("/login")}
            className="flex items-center gap-2"
          >
            Join
          </Button>
        </div>
      </header>

      {/* Hero Section */}
      <section className="relative min-h-screen flex items-center justify-center px-6 py-20 md:py-32">
        <div className="max-w-7xl mx-auto text-center">
          <div className="inline-block animate-fade-in">
            <Icon name="briefcase" className="h-12 w-12 text-orange-600 mx-auto mb-6" />
          </div>
          <h1 className="text-5xl md:text-6xl lg:text-7xl font-extrabold text-orange-900 leading-tight mb-6 animate-fade-in">
            Find<br />
            Secure<br />
            Remote<br />
            Opportunities
          </h1>
          <p className="text-lg md:text-xl text-orange-600 max-w-2xl mb-10 animate-fade-in">
            Discover remote job opportunities scored against your skills, send personalized proposals, and track your applications in one seamless workflow.
          </p>
          <div className="flex flex-col sm:flex-row gap-4 justify-center animate-fade-in-delay">
            <Button
              variant="orange"
              size="md"
              onClick={() => navigate("/login")}
              className="w-full sm:w-auto"
            >
              Get Started
            </Button>
            <Button
              variant="orange-outline"
              size="md"
              className="w-full sm:w-auto"
            >
              Explore Features
            </Button>
          </div>
        </div>
      </section>

      {/* Features Section */}
      <section className="py-20 px-6 md:py-32 bg-orange-50">
        <div className="max-w-7xl mx-auto">
          <div className="text-center mb-16">
            <h2 className="text-3xl md:text-4xl font-bold text-orange-900 mb-4">Features</h2>
            <p className="text-orange-600 max-w-2xl mx-auto">The features that make LeadGen the best platform for finding and securing remote opportunities</p>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
            {/* Feature 1 */}
            <div className="group rounded-xl bg-white p-6 hover:bg-orange-50 transition-shadow duration-300 shadow-sm">
              <div className="h-10 w-10 rounded-md flex items-center justify-center mb-5 bg-orange-100">
                <Icon name="leads" className="h-5 w-5 text-orange-600" />
              </div>
              <h3 className="text-xl font-bold text-orange-900 group-hover:text-orange-600 transition-colors">Scored Matches</h3>
              <p className="text-orange-500 mt-2 line-clamp-2">Opportunities scored against your skills, so the good ones float to the top.</p>
            </div>
            {/* Feature 2 */}
            <div className="group rounded-xl bg-white p-6 hover:bg-orange-50 transition-shadow duration-300 shadow-sm">
              <div className="h-10 w-10 rounded-md flex items-center justify-center mb-5 bg-orange-100">
                <Icon name="send" className="h-5 w-5 text-orange-600" />
              </div>
              <h3 className="text-xl font-bold text-orange-900 group-hover:text-orange-600 transition-colors">One-Click Outreach</h3>
              <p className="text-orange-500 mt-2 line-clamp-2">Personalised proposals, LinkedIn messages and emails with one click.</p>
            </div>
            {/* Feature 3 */}
            <div className="group rounded-xl bg-white p-6 hover:bg-orange-50 transition-shadow duration-300 shadow-sm">
              <div className="h-10 w-10 rounded-md flex items-center justify-center mb-5 bg-orange-100">
                <Icon name="activity" className="h-5 w-5 text-orange-600" />
              </div>
              <h3 className="text-xl font-bold text-orange-900 group-hover:text-orange-600 transition-colors">Application Pipeline</h3>
              <p className="text-orange-500 mt-2 line-clamp-2">Track saved → applied → hired in one board.</p>
            </div>
            {/* Feature 4 */}
            <div className="group rounded-xl bg-white p-6 hover:bg-orange-50 transition-shadow duration-300 shadow-sm">
              <div className="h-10 w-10 rounded-md flex items-center justify-center mb-5 bg-orange-100">
                <Icon name="fileText" className="h-5 w-5 text-orange-600" />
              </div>
              <h3 className="text-xl font-bold text-orange-900 group-hover:text-orange-600 transition-colors">Resume & Skill Insights</h3>
              <p className="text-orange-500 mt-2 line-clamp-2">Review your experience and spot skills to build.</p>
            </div>
          </div>
        </div>
      </section>

      {/* How It Works Section */}
      <section className="py-20 px-6 md:py-32 bg-white">
        <div className="max-w-7xl mx-auto">
          <div className="text-center mb-16">
            <h2 className="text-3xl md:text-4xl font-bold text-orange-900 mb-4">How It Works</h2>
            <p className="text-orange-600 max-w-2xl mx-auto">A simple 4-step journey to your next remote role</p>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-4 gap-8">
            <div className="group rounded-xl bg-white p-8 text-center border border-orange-200/50 hover:shadow-lg transition-shadow duration-300">
              <div className="h-14 w-14 rounded-xl bg-orange-100 mx-auto mb-6 flex items-center justify-center">
                <Icon name="briefcase" className="h-7 w-7 text-orange-600" />
              </div>
              <h3 className="text-xl font-bold text-orange-900 mb-2">1. Discover</h3>
              <p className="text-orange-500">Browse 50,000+ remote opportunities scored against your skills</p>
            </div>
            <div className="group rounded-xl bg-white p-8 text-center border border-orange-200/50 hover:shadow-lg transition-shadow duration-300">
              <div className="h-14 w-14 rounded-xl bg-orange-100 mx-auto mb-6 flex items-center justify-center">
                <Icon name="send" className="h-7 w-7 text-orange-600" />
              </div>
              <h3 className="text-xl font-bold text-orange-900 mb-2">2. Apply</h3>
              <p className="text-orange-500">One-click outreach and personalized proposals to hiring managers</p>
            </div>
            <div className="group rounded-xl bg-white p-8 text-center border border-orange-200/50 hover:shadow-lg transition-shadow duration-300">
              <div className="h-14 w-14 rounded-xl bg-orange-100 mx-auto mb-6 flex items-center justify-center">
                <Icon name="activity" className="h-7 w-7 text-orange-600" />
              </div>
              <h3 className="text-xl font-bold text-orange-900 mb-2">3. Track</h3>
              <p className="text-orange-500">Monitor your application pipeline from saved to hired in one board</p>
            </div>
            <div className="group rounded-xl bg-white p-8 text-center border border-orange-200/50 hover:shadow-lg transition-shadow duration-300">
              <div className="h-14 w-14 rounded-xl bg-orange-100 mx-auto mb-6 flex items-center justify-center">
                <Icon name="fileText" className="h-7 w-7 text-orange-600" />
              </div>
              <h3 className="text-xl font-bold text-orange-900 mb-2">4. Hire</h3>
              <p className="text-orange-500">Get hired and manage your remote career growth</p>
            </div>
          </div>
        </div>
      </section>

      {/* Why Choose LeadGen Section */}
      <section className="py-20 px-6 md:py-32 bg-white">
        <div className="max-w-7xl mx-auto">
          <div className="text-center mb-16">
            <h2 className="text-3xl md:text-4xl font-bold text-orange-900 mb-4">Why Choose LeadGen?</h2>
            <p className="text-orange-600 max-w-2xl mx-auto">The intelligent platform for your job search</p>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-6">
            <div className="group rounded-xl bg-white p-6 border border-orange-200/50 hover:shadow-lg transition-shadow duration-300">
              <div className="h-10 w-10 rounded-md flex items-center justify-center mb-5 bg-orange-100">
                <Icon name="leads" className="h-5 w-5 text-orange-600" />
              </div>
              <h3 className="text-font-bold text-orange-900 mb-2">Intelligent Scoring</h3>
              <p className="text-orange-500">Opportunities ranked by skill match, saving you hours of manual searching</p>
            </div>
            <div className="group rounded-xl bg-white p-6 border border-orange-200/50 hover:shadow-lg transition-shadow duration-300">
              <div className="h-10 w-10 rounded-md flex items-center justify-center mb-5 bg-orange-100">
                <Icon name="send" className="h-5 w-5 text-orange-600" />
              </div>
              <h3 className="text-font-bold text-orange-900 mb-2">Speed</h3>
              <p className="text-orange-500">Apply to opportunities in seconds with one-click outreach and personalized templates</p>
            </div>
            <div className="group rounded-xl bg-white p-6 border border-orange-200/50 hover:shadow-lg transition-shadow duration-300">
              <div className="h-10 w-10 rounded-md flex items-center justify-center mb-5 bg-orange-100">
                <Icon name="activity" className="h-5 w-5 text-orange-600" />
              </div>
              <h3 className="text-font-bold text-orange-900 mb-2">Transparency</h3>
              <p className="text-orange-500">Full pipeline tracking from application to hire, with real-time status updates</p>
            </div>
          </div>
        </div>
      </section>

      {/* Final CTA Section */}
      <section className="relative overflow-hidden py-24 px-6 md:py-32 bg-orange-600">
        <div className="absolute inset-0">
          <div className="absolute top-0 right-0 w-64 h-64 bg-orange-500/20 rounded-full blur-3xl" />
        </div>
        <div className="max-w-3xl mx-auto text-center">
          <h2 className="text-4xl md:text-5xl font-extrabold text-white mb-6">Start Your Journey</h2>
          <p className="text-orange-100 mb-8 max-w-2xl mx-auto">Join thousands of professionals finding their next remote opportunity. Your dream job is waiting.</p>
          <div className="flex flex-col sm:flex-row gap-4 justify-center">
            <Button
              variant="orange"
              size="md"
              onClick={() => navigate("/login")}
              className="w-full sm:w-auto"
            >
              Get Started Free
            </Button>
            <Button
              variant="orange-outline"
              size="md"
              className="w-full sm:w-auto"
            >
              Learn More
            </Button>
          </div>
        </div>
      </section>

      {/* Footer */}
      <footer className="bg-orange-900 text-orange-100 py-12 px-6 md:px-12">
        <div className="max-w-7xl mx-auto">
          <div className="grid grid-cols-2 md:grid-cols-4 gap-8 mb-12">
            <div>
              <h3 className="text-xl font-bold text-orange-100 mb-4">LeadGen</h3>
              <p className="text-orange-300">Find and secure remote opportunities</p>
            </div>
            <nav>
              <ul className="space-y-2">
                <li>
                  <a href="#features" className="hover:text-orange-200 transition-colors">Features</a>
                </li>
                <li>
                  <a href="#how-it-works" className="hover:text-orange-200 transition-colors">How It Works</a>
                </li>
                <li>
                  <a href="#why-choose" className="hover:text-orange-200 transition-colors">Why Choose</a>
                </li>
              </ul>
            </nav>
            <nav>
              <ul className="space-y-2">
                <li>
                  <a href="#" className="hover:text-orange-200 transition-colors">Twitter</a>
                </li>
                <li>
                  <a href="#" className="hover:text-orange-200 transition-colors">LinkedIn</a>
                </li>
                <li>
                  <a href="#" className="hover:text-orange-200 transition-colors">GitHub</a>
                </li>
              </ul>
            </nav>
            <div>
              <h4 className="text-sm font-medium text-orange-300 mb-4">Company</h4>
              <ul className="space-y-2">
                <li>
                  <a href="#" className="hover:text-orange-200 transition-colors">About</a>
                </li>
                <li>
                  <a href="#" className="hover:text-orange-200 transition-colors">Privacy</a>
                </li>
                <li>
                  <a href="#" className="hover:text-orange-200 transition-colors">Terms</a>
                </li>
              </ul>
            </div>
          </div>
          <div className="pt-8 border-t border-orange-300/50">
            <p className="text-sm text-orange-400">2024 LeadGen. All rights reserved.</p>
          </div>
        </div>
      </footer>
    </div>
  );
}