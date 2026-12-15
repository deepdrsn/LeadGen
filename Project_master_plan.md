# LEADGEN — MASTER PROJECT PLAN AND CODING AGENT INSTRUCTIONS

## 1. Project Identity

**Project Name:** LeadGen

**Full Title:** An Intelligent Career Opportunity Discovery, Recommendation and Management System

**Academic Context:** Tribhuvan University — BCA 8th Semester Final Year Project (6 Credit Hours)

**Project Type:** Full-stack web application with intelligent recommendation and data-processing capabilities.

### Project Vision

LeadGen aims to help students, fresh graduates, job seekers and freelancers discover suitable career opportunities through intelligent matching, manage their applications, identify missing skills and make better career decisions.

The system should not simply aggregate job listings. Its primary purpose is to analyse candidate profiles and opportunity requirements, identify relevant opportunities, explain why they are suitable and assist users throughout their job-search process.

---

## 2. Important Instructions for the Coding Agent

You are working on an existing, partially developed project.

Do NOT assume that the existing implementation is correct, complete or aligned with this updated project vision.

Before making changes:

1. Inspect the complete repository structure.
2. Read the README, documentation, configuration files and existing development instructions.
3. Understand the existing backend architecture, frontend architecture, database structure and API endpoints.
4. Identify implemented, partially implemented, broken and undocumented features.
5. Run the existing application and tests wherever possible.
6. Identify existing bugs, security weaknesses and architectural problems.
7. Compare the current implementation against the requirements in this document.

### Critical development rules

- Do not delete working functionality without a clear reason.
- Do not rewrite the entire application simply because you prefer another framework.
- Preserve the existing technology stack unless there is a technically justified reason to change it.
- Do not introduce unnecessary dependencies.
- Prefer free and open-source technologies.
- Avoid paid APIs and services as mandatory dependencies.
- Never hardcode API keys, passwords, tokens or secrets.
- Do not use fake data as if it were real job listings.
- Clearly distinguish real, imported, manually submitted and demonstration data.
- Do not claim that an external integration works unless it has been implemented and tested.
- Write maintainable, modular and documented code.
- Add appropriate tests for new functionality.
- Update documentation whenever architecture, APIs or database models change.

**Work in small, verifiable stages. Do not attempt to modify the entire project in one operation.**

---

## 3. Target Users

The system should support:

### A. Job Seekers

- Students
- Fresh graduates
- Entry-level applicants
- Experienced professionals
- Remote job seekers

### B. Freelancers

- Freelancers looking for projects
- Independent service providers
- People seeking remote contract opportunities

### C. Administrator

The administrator manages platform data and system operations.

Administrative capabilities should include:

- User management
- Opportunity management
- Source management
- Review of manually submitted opportunities
- Monitoring duplicate listings
- Basic system analytics

---

## 4. Core Functional Requirements

### Module 1: Authentication and User Management

Implement:

- User registration
- Login and logout
- Secure password hashing
- Password recovery
- User roles and authorization
- Profile management
- Session management

Improve any existing authentication weaknesses.

Sessions should remain valid according to a properly designed expiration and renewal strategy. Avoid storing passwords or sensitive authentication information insecurely.

### Module 2: Candidate Profile and Resume Management

Users should be able to:

- Create and update their professional profiles.
- Upload resumes in supported formats such as PDF and DOCX.
- Store education and work experience.
- Add technical and non-technical skills.
- Add preferred job categories.
- Select preferred employment types.
- Set location and remote-work preferences.

The system should extract relevant information from uploaded resumes.

Extractable information may include:

- Skills
- Education
- Experience
- Certifications
- Projects
- Professional summary

Users must be able to review and correct extracted information before it is used for recommendations.

### Module 3: Opportunity Discovery and Aggregation

Support discovery of:

- Full-time jobs
- Part-time jobs
- Internships
- Remote opportunities
- Freelance projects
- Entry-level opportunities

Implement manageable and legally appropriate data sources.

Potential approaches:

- Public RSS feeds where permitted.
- Official APIs where available.
- Manual opportunity submissions.
- Administrator-managed opportunity imports.
- Other permitted public data sources.

Do not scrape websites in violation of their terms or bypass authentication and access restrictions.

Each opportunity should contain, where available:

- Title
- Company or client
- Description
- Required skills
- Experience level
- Location
- Employment type
- Salary or budget
- Original source
- Original application URL
- Posting date
- Expiry date
- Last verification date

The original source link must remain available so users can apply through the original platform.

### Module 4: Intelligent Job Matching and Recommendation Engine

This is one of the most important modules and should become the main technical contribution of LeadGen.

The system should compare candidate profiles with opportunity requirements.

Start with an explainable weighted matching algorithm.

Possible matching factors:

- Skills compatibility
- Experience compatibility
- Education compatibility
- Location compatibility
- Employment preference
- Other relevant profile preferences

Generate a suitability score and rank opportunities accordingly.

The recommendation result should explain:

- Why an opportunity was recommended.
- Which candidate skills match.
- Which required skills are missing.
- Which requirements are only partially satisfied.

Example:

Candidate skills:

Python, Java, SQL, React

Job requirements:

Python, Django, SQL, REST API

Expected result:

- Matching skills: Python, SQL
- Missing skills: Django, REST API
- Suitability score: calculated by the implemented algorithm

Do not use arbitrary or random match percentages.

After the weighted algorithm works correctly, consider improving it using semantic similarity and sentence embeddings.

Keep the recommendation engine modular so that different matching methods can be evaluated.

### Module 5: Duplicate Opportunity Detection

Identify potentially duplicate job and freelance listings.

The system should compare:

- Job titles
- Company or client names
- Descriptions
- Locations
- Application URLs
- Other relevant information

Start with text normalization and similarity-based detection.

Potentially duplicate listings should be flagged for consolidation or administrative review.

Do not automatically delete listings unless the duplicate relationship is sufficiently established.

Where the same opportunity exists on multiple platforms, preserve its original source links.

### Module 6: Opportunity Quality and Freshness Verification

Users should be able to understand the reliability and freshness of a listing.

Track:

- Original source
- Posting date
- Last checked date
- Expiry date
- Application URL
- Availability status
- Verification status

Possible statuses:

- Active
- Expired
- Unverified
- Source verified
- Needs review

Verification should mean that the source and listing were checked, not that the employer or vacancy is guaranteed to be legitimate.

Implement automated checks only where the source permits them. Otherwise, support manual verification.

### Module 7: Skill Gap Analysis

Compare a candidate's current skills with the requirements of selected opportunities.

Show:

- Skills already possessed
- Missing skills
- Partially matching skills
- Suggested skills to learn

Generate a structured learning roadmap based on missing skills.

Learning recommendations should be relevant and clearly distinguish system-generated suggestions from verified courses or external learning resources.

### Module 8: AI-Assisted Application Support

Provide optional assistance for:

- Cover letter generation
- Freelance proposal generation
- Professional outreach messages
- Resume improvement suggestions

Generated content must use the candidate's actual profile and the selected opportunity's information.

Users must be able to edit generated content before using it.

AI services should be optional. The core application must remain functional without a paid AI API.

Do not fabricate user experience, qualifications or achievements.

### Module 9: Application Tracking

Allow users to track opportunities they have applied to.

Suggested statuses:

- Saved
- Interested
- Applied
- Shortlisted
- Interview
- Rejected
- Offer received

Allow users to add:

- Application date
- Notes
- Interview dates
- Follow-up reminders
- Relevant documents
- Application outcome

The platform should not claim that an application was submitted automatically unless an actual permitted integration supports that action.

### Module 10: Application Analytics

Develop a dashboard that displays:

- Total saved opportunities
- Total applications
- Shortlisted applications
- Interviews
- Rejections
- Offers
- Application status distribution
- Opportunity categories
- Application trends over time

Use real user data rather than fabricated analytics.

### Module 11: Nepal-Focused Opportunity Discovery

Support users searching for opportunities in Nepal as well as international and remote opportunities.

Possible filters:

- Nepal
- City or location
- Remote
- International
- Internship
- Entry-level
- Full-time
- Part-time
- Freelance

Do not make unsupported claims about the availability of opportunities in any location.

---

## 5. Main Technical Contributions

The following areas should receive particular attention during development and academic documentation:

1. Resume parsing and structured skill extraction.
2. Explainable weighted job matching.
3. Semantic similarity-based opportunity recommendations.
4. Duplicate opportunity detection.
5. Opportunity freshness and verification tracking.
6. Skill-gap analysis.
7. Recommendation evaluation.

These components should be implemented and tested rather than merely described in documentation.

### Recommendation Engine Evaluation

Prepare a manually curated test dataset containing candidate profiles and job descriptions.

Evaluate the recommendation engine using suitable metrics, such as:

- Precision@K
- Recall@K
- F1-score where applicable
- Recommendation relevance feedback

Compare basic keyword matching with the improved matching approach.

Document the dataset, evaluation procedure, limitations and actual results.

Do not invent evaluation results.

---

## 6. Blockchain Decision

Blockchain-based escrow and payment handling are NOT part of the target project scope.

LeadGen is primarily an opportunity discovery, recommendation and application management platform.

Users should apply or communicate through the original opportunity source.

Do not introduce:

- Cryptocurrency payments
- Smart-contract escrow
- Blockchain-based transactions
- Wallet management

Remove or isolate existing blockchain-related modules only after auditing dependencies and confirming that they are not required by other working features.

---

## 7. Architecture and Technology Stack

First inspect the existing architecture.

The repository currently uses a Rust/Axum backend, SQLite database and React/TypeScript frontend, according to its existing project documentation.

Prefer maintaining this stack if it can support the requirements.

Possible architectural responsibilities:

### Backend

- Authentication and authorization
- REST API
- User profiles
- Resume processing
- Opportunity management
- Matching engine
- Duplicate detection
- Application tracking
- Analytics
- Administrative operations

### Frontend

- Landing page
- Authentication screens
- User dashboard
- Candidate profile
- Resume management
- Opportunity discovery
- Recommendation results
- Skill-gap analysis
- Application tracker
- Analytics dashboard
- Admin dashboard

### Database

Design appropriate entities and relationships for:

- Users
- Profiles
- Resumes
- Skills
- Opportunities
- Opportunity sources
- Opportunity skills
- Recommendations
- Applications
- User feedback
- Notifications

Avoid unnecessary database complexity.

Use appropriate indexes, constraints and relationships.

---

## 8. Security and Reliability

Implement appropriate protections for:

- Password storage
- Authentication
- Authorization
- File uploads
- Input validation
- API endpoints
- SQL injection
- Cross-site scripting
- Sensitive configuration
- Session expiration
- Error handling

Resume uploads must be validated for file type and size.

Users must only access their own private profile, resumes and application records unless explicitly authorized.

Administrative endpoints must be protected.

---

## 9. Development Environment Constraints

The project must remain practical to develop and run on the existing hardware.

Development machine:

- HP EliteBook 8470p
- Intel Core i7-3520M
- 8 GB RAM
- SSD
- Windows 10 Pro
- VS Code
- Python
- Node.js
- Git

Development preferences:

- Free and open-source tools.
- Lightweight dependencies.
- Windows-compatible instructions.
- Avoid unnecessary Docker usage.
- Avoid large locally hosted AI models.
- Prefer API-based or lightweight optional AI features.
- Provide copy-paste commands suitable for Windows terminals.
- Clearly state whether a command is for PowerShell or Command Prompt.

The system should be runnable locally without expensive infrastructure.

---

## 10. Testing Requirements

Test each module independently and test important workflows across the entire application.

Required testing areas:

- Authentication
- User authorization
- Resume uploads
- Resume parsing
- Opportunity creation and importing
- Recommendation algorithm
- Duplicate detection
- Application tracking
- Skill-gap analysis
- Analytics
- API validation
- Error handling
- Frontend integration

Maintain existing working tests and add tests for newly implemented features.

Do not report tests as passing unless they have actually been executed successfully.

Document known failures and limitations.

---

## 11. Academic Documentation

The project must be suitable for a Tribhuvan University BCA 8th Semester final-year project.

Maintain documentation throughout development.

Required documentation should cover:

1. Introduction
2. Problem statement
3. Objectives
4. Scope and limitations
5. Literature review
6. Requirement analysis
7. Feasibility study
8. Software development methodology
9. System architecture
10. Use-case diagram
11. DFD diagrams
12. ER diagram
13. Database design
14. Algorithm design
15. Implementation
16. Testing and results
17. Screenshots
18. Conclusion
19. Future enhancements
20. References

Clearly distinguish existing inherited components from new implementations and modifications.

Document the actual work performed during this project.

---

## 12. Development Roadmap

Follow these stages in order.

### Phase 1 — Repository Audit

- Understand the existing project.
- Run the application.
- Inspect backend and frontend.
- Review database.
- Run tests.
- Identify broken and incomplete features.
- Identify blockchain dependencies.
- Produce an implementation gap report.

Do not begin major feature development before completing this phase.

### Phase 2 — Foundation and Stabilization

- Fix critical bugs.
- Improve authentication.
- Resolve database and session issues.
- Establish a reliable local development workflow.
- Ensure frontend/backend integration works.

### Phase 3 — Resume and Profile Intelligence

- Improve profile management.
- Implement resume uploads.
- Implement resume parsing.
- Implement skill extraction.
- Allow users to review extracted information.

### Phase 4 — Opportunity Management

- Improve opportunity models.
- Implement permitted imports and manual submissions.
- Add filters.
- Implement duplicate detection.
- Add freshness and verification tracking.

### Phase 5 — Recommendation Engine

- Implement weighted matching.
- Display explainable match scores.
- Implement missing-skill identification.
- Add semantic matching if practical.
- Evaluate recommendation quality.

### Phase 6 — Career Assistance

- Implement skill-gap analysis.
- Implement learning recommendations.
- Add optional AI-assisted cover letters and proposals.

### Phase 7 — Application Management and Analytics

- Implement application tracking.
- Add reminders.
- Develop the user dashboard.
- Implement application analytics.

### Phase 8 — Testing and Finalization

- Run comprehensive tests.
- Fix security and reliability issues.
- Improve UI/UX.
- Prepare deployment.
- Complete technical documentation.
- Prepare academic diagrams.
- Prepare project demonstration and defence materials.

---

## 13. Required Agent Behaviour

At the beginning of the project, produce these files:

- `PROJECT_AUDIT.md`
- `IMPLEMENTATION_ROADMAP.md`
- `ARCHITECTURE.md`
- `FEATURE_STATUS.md`

The audit must classify each existing feature as:

- Fully implemented and tested
- Implemented but needs improvement
- Partially implemented
- Documented but not implemented
- Broken
- Not required in the revised project

For every major task:

1. Explain what you intend to change.
2. Identify affected files and modules.
3. Explain potential risks.
4. Implement the change.
5. Run relevant tests.
6. Report exactly what changed.
7. Document remaining issues.

Never claim completion based only on generated code.

Do not make large architectural changes without explaining why they are necessary.

---

## 14. Final Project Goal

The final LeadGen system should allow a user to:

1. Register and create a professional profile.
2. Upload a resume.
3. Extract and manage their skills.
4. Discover relevant job and freelance opportunities.
5. Receive ranked and explainable recommendations.
6. Identify missing skills.
7. Detect duplicate and outdated listings.
8. Generate optional application assistance.
9. Track applications.
10. Analyse their job-search progress.

The final application must be functional, tested, understandable, maintainable and demonstrable.

**Primary objective: Build a reliable intelligent career opportunity platform with a properly implemented and evaluated recommendation engine, rather than a collection of loosely connected features.**