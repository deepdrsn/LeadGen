import { Link } from "react-router-dom";
import { Icon } from "../components/Icon";

const features = [
  { icon: "search", title: "Discover better leads", text: "Pull relevant opportunities from your configured sources into one organized workspace." },
  { icon: "dashboard", title: "Score with confidence", text: "Prioritize opportunities using skill, location, and freshness signals." },
  { icon: "send", title: "Reach out personally", text: "Generate proposals, LinkedIn messages, and emails tailored to each lead." },
  { icon: "clients", title: "Build lasting relationships", text: "Convert opportunities into clients and keep relationship details organized." },
  { icon: "activity", title: "See your progress", text: "Move leads through a clear application pipeline and follow-up process." },
  { icon: "briefcase", title: "Keep work connected", text: "Manage discovery, applications, resumes, and follow-ups from one place." },
];

export default function Landing() {
  return (
    <div className="landing-page">
      <nav className="landing-nav container">
        <Link className="brand" to="/"><span className="brand-mark">L</span><span>Lead<span className="brand-orange">Gen</span></span></Link>
        <div className="nav-links"><a href="#features">Features</a><a href="#workflow">How it works</a><a href="#about">About</a></div>
        <div className="nav-actions"><Link className="nav-login" to="/login">Sign in</Link><Link className="btn btn-primary" to="/signup">Get started ↗</Link></div>
      </nav>

      <section className="hero container">
        <div className="hero-copy">
          <span className="pill">✦ A calmer way to find your next opportunity</span>
          <h1 className="display">Find work that fits.<br/><span className="accent">Keep moving</span><br/>forward.</h1>
          <p>Searching, keeping track, and following up can take over your day. LeadGen brings those steps together so you can focus on the opportunities that feel right.</p>
          <div className="hero-actions"><Link className="btn btn-primary" to="/signup">Create your account <Icon name="arrowUp" className="h-4 w-4" /></Link><a className="btn btn-secondary" href="#features">See how it works</a></div>
          <div className="hero-proof">Your opportunities, all in one place.<small>Review every application yourself. LeadGen never submits on your behalf.</small></div>
        </div>
        <div className="hero-visual">
          <div className="preview">
            <div className="preview-top"><b>LEADGEN / WORKSPACE PREVIEW</b><span>EXAMPLE DATA</span></div>
            <h3>Your opportunities at a glance</h3>
            <div className="preview-stats"><div><small>Total leads</small><b>1,284</b></div><div><small>Qualified</small><b>386</b></div><div><small>Avg. score</small><b>82.6</b></div></div>
            <h4>Lead activity</h4>
            <div className="preview-chart">{[35,55,44,70,58,84,67,96,76,90,62,100].map((height, index) => <i key={index} style={{ height: `${height}%` }} />)}</div>
            {[["Northstar Studio",94],["Brightpath Labs",88],["Fieldnote Creative",82]].map(([name, score]) => <div className="preview-lead" key={String(name)}><b>{name}</b><span className="accent">{score}</span></div>)}
          </div>
        </div>
      </section>

      <div className="trust"><div className="container"><span>ONE WORKSPACE TO MOVE YOUR PIPELINE</span><b>DISCOVER</b><b>QUALIFY</b><b>CONNECT</b><b>GROW</b></div></div>

      <section className="section container" id="features">
        <div className="kicker">LESS TAB-HOPPING, MORE FOLLOW-THROUGH</div>
        <h2>Make room for the<br/>work that <span className="accent">matters.</span></h2>
        <p className="section-intro">Keep your search, applications, and conversations connected. No pressure to automate everything — just a clearer place to decide what to do next.</p>
        <div className="features">{features.map((feature) => (
          <article className="feature" key={feature.title}><div className="feature-icon"><Icon name={feature.icon} className="h-5 w-5" /></div><h3>{feature.title}</h3><p>{feature.text}</p></article>
        ))}</div>
      </section>

      <section className="workflow" id="workflow">
        <div className="container workflow-grid">
          <div><div className="kicker">ONE STEP AT A TIME</div><h2 className="display">A job search that feels a little more <span className="accent">manageable.</span></h2><p className="muted">Start wherever you are. LeadGen helps you keep the next step from slipping through the cracks.</p><Link className="btn btn-primary" to="/signup">Set up your workspace <Icon name="arrowUp" className="h-4 w-4" /></Link></div>
          <div>{[
            ["01","Discover","Find relevant leads and opportunities from your available sources."],
            ["02","Evaluate","Review lead details and scoring to prioritize your next move."],
            ["03","Connect","Prepare personalized outreach and keep conversation context."],
            ["04","Grow","Manage clients, applications, and follow-ups in one place."],
          ].map(([number,title,text]) => <div className="step" key={number}><span>{number}</span><div><h3>{title}</h3><p>{text}</p></div></div>)}</div>
        </div>
      </section>

      <section className="container cta" id="about">
        <div className="kicker">READY WHEN YOU ARE</div>
        <h2>Start with one opportunity.<br/>We’ll help with the <span className="accent">rest.</span></h2>
        <p>Make a free account and give your search a home.</p>
        <Link className="btn btn-primary" to="/signup">Create your account <Icon name="arrowUp" className="h-4 w-4" /></Link>
      </section>

      <footer className="container footer"><Link className="brand" to="/"><span className="brand-mark">L</span><span>Lead<span className="brand-orange">Gen</span></span></Link><span>Find. Connect. Grow.</span><div className="footer-links"><Link to="/login">Sign in</Link><Link to="/signup">Get started</Link></div></footer>
    </div>
  );
}
